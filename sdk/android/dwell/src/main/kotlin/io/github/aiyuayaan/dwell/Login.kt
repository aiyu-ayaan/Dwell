package io.github.aiyuayaan.dwell

/** Who is signed in, as the app's own login knows it. */
public sealed class DwellWho {
    /** The ID token of the login service, or the token that your backend signed for Dwell. */
    public class Token(public val token: String) : DwellWho() {
        /** Without the token, so that it is in no log. */
        override fun toString(): String = "Token(…)"
    }
    /** Nobody. The next person is somebody else. */
    public object Nobody : DwellWho()
    /** Not ready yet, offline, or an error. This never signs anybody out. */
    public object Unknown : DwellWho()
}

/**
 * How Dwell finds out who is signed in, so that the app calls neither `identify` nor `reset`.
 *
 * It is called on a thread of the library. Call `answer` once, from any thread, within 10 seconds. `fresh` asks for a new
 * token instead of a saved one. Call [Dwell.loginChanged] when somebody signed in or out.
 */
public fun interface DwellLogin {
    public fun ask(fresh: Boolean, answer: (DwellWho) -> Unit)
}
