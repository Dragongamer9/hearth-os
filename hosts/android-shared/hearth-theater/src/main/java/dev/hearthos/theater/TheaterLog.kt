package dev.hearthos.theater

/** Where Theater's shared parts write their log lines: each app points it at its own log (Hearth TV's Logs, Hearth Truck's TruckLog). */
object TheaterLog {
    @Volatile var sink: (String) -> Unit = {}
    fun add(line: String) = try { sink(line) } catch (_: Exception) {}
}
