package io.github.aiyuayaan.dwell

import android.database.Cursor
import android.database.DatabaseErrorHandler
import android.database.DatabaseUtils
import android.database.sqlite.SQLiteDatabase
import android.database.sqlite.SQLiteDatabaseCorruptException
import android.database.sqlite.SQLiteException
import java.io.File

/** An event that waits. `body` is the exact text that is sent, so its ID and time cannot change on a retry. */
internal class Event(val seq: Long, val id: String, val name: String, val ts: Long, val clock: Long, val run: String, val body: String)

/** A link or a piece of feedback. For a link, `id` is the visitor and `text` the token. */
internal class First(val seq: Long, val ask: Ask, val id: String, val person: String, val text: String, val tries: Int)

/** Everything that must outlive the process. Used from one thread only. */
internal class Store(private val file: File, private val maxBytes: Long) {
    private lateinit var db: SQLiteDatabase
    private var state = HashMap<String, String>()
    private var changing = false
    var inMemory = false
        private set
    var events = 0
        private set
    private var bytes = 0L

    init {
        try {
            open()
        } catch (e: RuntimeException) {
            val disk = if (::db.isInitialized) db else null
            try {
                // Only for a damaged file. One that cannot be opened now may be whole at the next start.
                if (e !is SQLiteDatabaseCorruptException && e.javaClass != SQLiteException::class.java) throw e
                repair(disk)
            } catch (_: RuntimeException) {
                toMemory(disk)
            }
        }
    }

    private fun open() {
        file.parentFile?.mkdirs()
        db = SQLiteDatabase.openOrCreateDatabase(file.path, null, KEEP)
        if (DatabaseUtils.stringForQuery(db, "PRAGMA quick_check(1)", null) != "ok") throw SQLiteDatabaseCorruptException()
        tables(db)
        readState(db)
        // One row that cannot be read must not keep the others waiting.
        whole {
            drop("events", "typeof(id) || typeof(name) || typeof(run) || typeof(body) <> 'texttexttexttext' OR typeof(ts) || typeof(clock) || typeof(size) <> 'integerintegerinteger' OR length(body) > 100000")
            drop("first", "ask NOT IN ('LINK', 'FEEDBACK') OR typeof(id) || typeof(person) || typeof(text) <> 'texttexttext' OR length(text) > 100000")
        }
        countAll()
    }

    /** What can still be read moves to a new file. Without a readable yes, events and links do not. */
    private fun repair(disk: SQLiteDatabase?) {
        val fresh = File("${file.path}.new")
        SQLiteDatabase.deleteDatabase(fresh)
        db = SQLiteDatabase.openOrCreateDatabase(fresh.path, null, KEEP)
        tables(db)
        state.clear()
        try { disk?.let(::readState) } catch (_: SQLiteException) { }
        whole {
            for ((name, value) in state) db.execSQL("INSERT INTO state VALUES (?, ?)", arrayOf(name, value))
            var lost = 0
            if (disk != null) for ((table, columns) in TABLES) lost += copy(disk, table, columns)
            if (this["consent"] != "yes") {
                lost += DatabaseUtils.queryNumEntries(db, "events").toInt()
                deleteEventsAndLinks()
            }
            count(INVALID, lost.coerceAtLeast(1))
        }
        close(disk)
        close(db)
        // A journal of the damaged file must not be played into the new one.
        for (end in listOf("-journal", "-wal", "-shm")) File(file.path + end).delete()
        if (!fresh.renameTo(file)) throw SQLiteException("The damaged file stays.")
        open()
    }

    operator fun get(name: String): String = state[name].orEmpty()

    operator fun set(name: String, value: String) {
        if (state[name] == value) return
        state[name] = value
        db.execSQL("INSERT OR REPLACE INTO state VALUES (?, ?)", arrayOf(name, value))
    }

    fun number(name: String): Long = this[name].toLongOrNull() ?: 0

    fun count(name: String, more: Int) { if (more > 0) this[name] = "${number(name) + more}" }

    /** All of it or nothing. When the storage fails, it goes on in memory and does `work` again, so nothing outside the store may change in it. */
    fun <T> change(work: () -> T): T {
        if (changing) return work()
        changing = true
        val before = Triple(HashMap(state), events, bytes)
        try {
            return whole(work)
        } catch (e: SQLiteException) {
            if (inMemory) throw e
            state = before.first
            events = before.second
            bytes = before.third
            toMemory(db)
            return whole(work)
        } finally {
            changing = false
        }
    }

    private fun <T> whole(work: () -> T): T {
        db.beginTransaction()
        try {
            return work().also { db.setTransactionSuccessful() }
        } finally {
            db.endTransaction()
        }
    }

    /** If the queue is full, the oldest go. Those are counted. */
    fun add(id: String, name: String, ts: Long, clock: Long, run: String, body: String) {
        val size = body.toByteArray().size
        db.execSQL("INSERT INTO events (id, name, ts, clock, run, body, size) VALUES (?, ?, ?, ?, ?, ?, ?)", arrayOf<Any>(id, name, ts, clock, run, body, size))
        events++
        bytes += size
        while (bytes > maxBytes) {
            var oldest = 0L
            var lost = 0
            rows("SELECT seq, size, name FROM events ORDER BY seq LIMIT 1") {
                oldest = it.getLong(0)
                bytes -= it.getLong(1)
                if (it.getString(2) != DROPPED) lost = 1
            }
            db.execSQL("DELETE FROM events WHERE seq = $oldest")
            events--
            count(FULL, lost)
        }
    }

    /** The oldest event and those that can share its time of sending: of the same clock within a second, or all from earlier runs. */
    fun batch(run: String, most: Int, mostBytes: Int): List<Event> {
        var same = ""
        rows("SELECT run, ts - clock FROM events ORDER BY seq LIMIT 1") {
            same = if (it.getString(0) == run) "run = ?1 AND ts - clock BETWEEN ${it.getLong(1) - 1000} AND ${it.getLong(1) + 1000}" else "run <> ?1"
        }
        val found = ArrayList<Event>()
        if (same.isEmpty()) return found
        var total = 0L
        db.rawQuery("SELECT seq, id, name, ts, clock, run, body, size FROM events WHERE $same ORDER BY seq LIMIT $most", arrayOf(run)).use {
            while (it.moveToNext()) {
                total += it.getLong(7) + 1
                if (total > mostBytes && found.isNotEmpty()) break
                found += Event(it.getLong(0), it.getString(1), it.getString(2), it.getLong(3), it.getLong(4), it.getString(5), it.getString(6))
            }
        }
        // The server refuses a whole batch for one event that it cannot read, so a damaged one goes alone and is counted.
        val (good, damaged) = found.partition { event ->
            parse(event.body).let { it != null && it.opt("event_id") == event.id && isId(event.id) && isId(it.optString("visitor")) && isId(it.optString("session")) && it.optJSONObject("props") != null }
        }
        if (damaged.isEmpty()) return good
        delete(damaged)
        count(INVALID, damaged.size)
        return good.ifEmpty { batch(run, most, mostBytes) }
    }

    /** Some may be gone already, when consent was withdrawn while they were on their way. */
    fun delete(sent: List<Event>) {
        db.execSQL("DELETE FROM events WHERE seq IN (${sent.joinToString { "${it.seq}" }})")
        countAll()
    }

    fun deleteEventsAndLinks() {
        db.execSQL("DELETE FROM events")
        db.execSQL("DELETE FROM first WHERE ask = 'LINK'")
        events = 0
        bytes = 0
    }

    fun addFirst(ask: Ask, id: String, person: String, text: String, tries: Int = 0) =
        db.execSQL("INSERT INTO first (ask, id, person, text, tries) VALUES (?, ?, ?, ?, ?)", arrayOf<Any>(ask.name, id, person, text, tries))

    /** `skip`: the visitor whose link waits for a fresh token. */
    fun first(skip: String = ""): First? = change {
        var row = oldest(skip)
        while (row != null && !(isId(row.id) && (row.ask == Ask.LINK || parse(row.text)?.opt("id") == row.id))) {
            delete(row)
            count(INVALID, 1)
            row = oldest(skip)
        }
        row
    }

    private fun oldest(skip: String) = firsts("WHERE NOT (ask = 'LINK' AND id = '$skip') ORDER BY seq LIMIT 1").firstOrNull()

    fun link(visitor: String): First? = firsts("WHERE ask = 'LINK' AND id = '$visitor'").firstOrNull()

    fun has(row: First): Boolean = firsts("WHERE seq = ${row.seq}").isNotEmpty()

    fun messages(): Int = DatabaseUtils.queryNumEntries(db, "first").toInt()

    fun delete(row: First) = db.execSQL("DELETE FROM first WHERE seq = ${row.seq}")

    /** After a sign-out or a refusal while the storage fails. What still lies on the disk belongs to the time before it. */
    fun forgetDisk() { if (inMemory) SQLiteDatabase.deleteDatabase(file) }

    private fun firsts(which: String): List<First> {
        val found = ArrayList<First>()
        rows("SELECT seq, ask, id, person, text, tries FROM first $which") {
            found += First(it.getLong(0), Ask.valueOf(it.getString(1)), it.getString(2), it.getString(3), it.getString(4), it.getInt(5))
        }
        return found
    }

    private fun drop(table: String, damaged: String) {
        count(INVALID, DatabaseUtils.longForQuery(db, "SELECT COUNT(*) FROM $table WHERE $damaged", null).toInt())
        db.execSQL("DELETE FROM $table WHERE $damaged")
    }

    private fun rows(sql: String, each: (Cursor) -> Unit) = db.rawQuery(sql, null).use { while (it.moveToNext()) each(it) }

    private fun tables(db: SQLiteDatabase) {
        db.execSQL("CREATE TABLE IF NOT EXISTS state (name TEXT PRIMARY KEY, value TEXT NOT NULL)")
        // AUTOINCREMENT, because an answer finds its row by this number and a number must not be used twice.
        db.execSQL("CREATE TABLE IF NOT EXISTS events (seq INTEGER PRIMARY KEY AUTOINCREMENT, id TEXT NOT NULL, name TEXT NOT NULL, ts INTEGER NOT NULL, clock INTEGER NOT NULL, run TEXT NOT NULL, body TEXT NOT NULL, size INTEGER NOT NULL)")
        db.execSQL("CREATE TABLE IF NOT EXISTS first (seq INTEGER PRIMARY KEY AUTOINCREMENT, ask TEXT NOT NULL, id TEXT NOT NULL, person TEXT NOT NULL, text TEXT NOT NULL, tries INTEGER NOT NULL)")
    }

    private fun readState(from: SQLiteDatabase) = from.rawQuery("SELECT name, value FROM state WHERE typeof(name) || typeof(value) = 'texttext'", null).use {
        while (it.moveToNext()) state[it.getString(0)] = it.getString(1)
    }

    private fun countAll() = rows("SELECT COUNT(*), COALESCE(SUM(size), 0) FROM events") { events = it.getInt(0); bytes = it.getLong(1) }

    /** What can still be read comes along, the rest stays on the disk for the next start. Sending it twice, now and after a restart, counts once. */
    private fun toMemory(disk: SQLiteDatabase?) {
        inMemory = true
        db = SQLiteDatabase.create(null).also(::tables)
        for ((name, value) in state) db.execSQL("INSERT INTO state VALUES (?, ?)", arrayOf(name, value))
        if (disk != null) for ((table, columns) in TABLES) copy(disk, table, columns)
        if (this["consent"] != "yes") deleteEventsAndLinks()
        close(disk)
        countAll()
    }

    /** One row at a time, from both ends, because a damaged page takes everything with it that is read together. Gives how many could not be read. */
    private fun copy(from: SQLiteDatabase, table: String, columns: Int): Int {
        var low = 0L
        var high = Long.MAX_VALUE
        var broken = false
        for (order in listOf("ASC", "DESC")) while (true) {
            val row = try {
                from.rawQuery("SELECT * FROM $table WHERE seq > $low AND seq < $high ORDER BY seq $order LIMIT 1", null).use {
                    if (it.moveToNext()) Array<Any?>(columns) { i -> if (it.getType(i) == Cursor.FIELD_TYPE_INTEGER) it.getLong(i) else it.getString(i) } else null
                }
            } catch (_: RuntimeException) {
                broken = true
                null
            }
            val seq = row?.get(0) as? Long ?: break
            // A damaged page can give any number.
            if (seq <= low || seq >= high) { broken = true; break }
            db.execSQL("INSERT OR IGNORE INTO $table VALUES (${"?, ".repeat(columns - 1)}?)", row)
            if (order == "ASC") low = seq else high = seq
        }
        return if (!broken) 0 else if (high == Long.MAX_VALUE) 1 else (high - low - 1).coerceIn(1, 1_000_000).toInt()
    }

    private fun close(disk: SQLiteDatabase?) = try { disk?.close() } catch (_: SQLiteException) { }

    companion object {
        /** With their number of columns. */
        private val TABLES = listOf("first" to 6, "events" to 8)
        /** Android would delete a damaged file, with the answer about consent in it. */
        private val KEEP = DatabaseErrorHandler { }
        const val DROPPED = "events_dropped"
        const val FULL = "full"
        const val REFUSED = "refused"
        const val INVALID = "invalid"
    }
}
