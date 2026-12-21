package io.github.aiyuayaan.dwell

import android.content.Context
import android.net.ConnectivityManager
import androidx.work.Constraints
import androidx.work.ExistingWorkPolicy
import androidx.work.NetworkType
import androidx.work.OneTimeWorkRequest
import androidx.work.WorkManager
import androidx.work.Worker
import androidx.work.WorkerParameters
import androidx.work.workDataOf
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit

/** Sends what waits after the app left the front, also in a new process. The system stops a worker after 10 minutes. */
internal class SendWorker(context: Context, parameters: WorkerParameters) : Worker(context, parameters) {
    override fun doWork(): Result {
        val client = Dwell.forWorker(applicationContext) ?: return Result.success()
        val done = CountDownLatch(1)
        var wait: Long? = null
        client.drain(inputData.getBoolean(WAS_OFFLINE, false)) {
            wait = it
            done.countDown()
        }
        if (!done.await(9, TimeUnit.MINUTES)) wait = 60_000
        // The next work begins when this one is over. WorkManager's own waiting times do not know those of the server.
        wait?.let { schedule(applicationContext, ExistingWorkPolicy.APPEND_OR_REPLACE, it.coerceAtLeast(10_000)) }
        return Result.success()
    }

    companion object {
        private const val WAS_OFFLINE = "offline"

        fun schedule(context: Context, policy: ExistingWorkPolicy, ms: Long) {
            val offline = (context.getSystemService(Context.CONNECTIVITY_SERVICE) as ConnectivityManager).activeNetwork == null
            try {
                WorkManager.getInstance(context).enqueueUniqueWork(
                    "dwell-send", policy,
                    OneTimeWorkRequest.Builder(SendWorker::class.java)
                        .setConstraints(Constraints.Builder().setRequiredNetworkType(NetworkType.CONNECTED).build())
                        // Without a network the system waits for one, and then the time of the last failure does not count.
                        .setInitialDelay(if (offline) 0 else ms, TimeUnit.MILLISECONDS)
                        .setInputData(workDataOf(WAS_OFFLINE to offline))
                        .build(),
                )
            } catch (_: IllegalStateException) {
                // The app switched WorkManager off. Then the next start of the app sends.
            }
        }
    }
}
