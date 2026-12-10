package zenko.core

import java.time.LocalDate
import org.json.JSONArray
import org.json.JSONObject

data class Workout(val type: String, val mins: Int, val kcal: Int, val start: Long)

/** one day of Health Connect data, summed up (sleep belongs to the day you woke up) */
data class HealthDay(
    val day: LocalDate,
    val steps: Long = 0,
    val sleepMin: Int = 0,
    val sleepStart: Long = 0,
    val sleepEnd: Long = 0,
    val deep: Int = 0,
    val rem: Int = 0,
    val light: Int = 0,
    val awake: Int = 0,
    val rhr: Int = 0,
    val hrAvg: Int = 0,
    val hrMin: Int = 0,
    val hrMax: Int = 0,
    val kcal: Int = 0,
    val distanceM: Int = 0,
    val workouts: List<Workout> = emptyList(),
) {
    val empty get() = steps == 0L && sleepMin == 0 && rhr == 0 && hrAvg == 0 && kcal == 0 && workouts.isEmpty()

    fun toJson(): JSONObject = JSONObject().apply {
        put("d", day.toString())
        if (steps > 0) put("steps", steps)
        if (sleepMin > 0) {
            put("sleep_min", sleepMin); put("sleep_start", sleepStart); put("sleep_end", sleepEnd)
            put("deep", deep); put("rem", rem); put("light", light); put("awake", awake)
        }
        if (rhr > 0) put("rhr", rhr)
        if (hrAvg > 0) { put("hr_avg", hrAvg); put("hr_min", hrMin); put("hr_max", hrMax) }
        if (kcal > 0) put("kcal", kcal)
        if (distanceM > 0) put("dist_m", distanceM)
        if (workouts.isNotEmpty()) put("workouts", JSONArray(workouts.map {
            JSONObject().put("type", it.type).put("mins", it.mins).put("kcal", it.kcal).put("start", it.start)
        }))
    }

    companion object {
        fun parse(o: JSONObject): HealthDay? = runCatching {
            val w = o.optJSONArray("workouts")
            HealthDay(
                LocalDate.parse(o.getString("d")), o.optLong("steps"), o.optInt("sleep_min"), o.optLong("sleep_start"),
                o.optLong("sleep_end"), o.optInt("deep"), o.optInt("rem"), o.optInt("light"), o.optInt("awake"),
                o.optInt("rhr"), o.optInt("hr_avg"), o.optInt("hr_min"), o.optInt("hr_max"), o.optInt("kcal"), o.optInt("dist_m"),
                (0 until (w?.length() ?: 0)).map { i ->
                    val x = w!!.getJSONObject(i)
                    Workout(x.optString("type", "Workout"), x.optInt("mins"), x.optInt("kcal"), x.optLong("start"))
                },
            )
        }.getOrNull()

        /** the message the desktop reads (phone.rs read_phone) */
        fun message(days: List<HealthDay>): JSONObject =
            JSONObject().put("t", "health").put("days", JSONArray(days.filter { !it.empty }.map { it.toJson() }))
    }
}

/** sleep quality in words, from the share of deep + REM and the length */
fun sleepWords(d: HealthDay): String {
    if (d.sleepMin <= 0) return "no sleep recorded"
    val h = d.sleepMin / 60.0
    val restful = if (d.sleepMin > 0) (d.deep + d.rem) * 100 / d.sleepMin else 0
    val len = when {
        h >= 8 -> "a full night"
        h >= 7 -> "a good night"
        h >= 6 -> "a bit short"
        else -> "a short night"
    }
    return if (d.deep + d.rem > 0) "$len, $restful% deep and REM" else len
}
