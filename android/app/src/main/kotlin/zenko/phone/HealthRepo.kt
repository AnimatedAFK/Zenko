package zenko.phone

import android.content.Context
import androidx.health.connect.client.HealthConnectClient
import androidx.health.connect.client.HealthConnectFeatures
import androidx.health.connect.client.permission.HealthPermission
import androidx.health.connect.client.records.ActiveCaloriesBurnedRecord
import androidx.health.connect.client.records.DistanceRecord
import androidx.health.connect.client.records.ExerciseSessionRecord
import androidx.health.connect.client.records.HeartRateRecord
import androidx.health.connect.client.records.RestingHeartRateRecord
import androidx.health.connect.client.records.SleepSessionRecord
import androidx.health.connect.client.records.StepsRecord
import androidx.health.connect.client.records.TotalCaloriesBurnedRecord
import androidx.health.connect.client.request.AggregateRequest
import androidx.health.connect.client.request.ReadRecordsRequest
import androidx.health.connect.client.time.TimeRangeFilter
import java.time.Duration
import java.time.LocalDate
import java.time.ZoneId
import zenko.core.HealthDay
import zenko.core.Workout

/**
 * Reads the Fitbit Air's data the way Android shares it: Google Health (the Fitbit app) writes into Health Connect,
 * Zenko only reads. Steps, heart rate, calories and distance are summed per day; sleep belongs to the day you woke up.
 */
object HealthRepo {
    val PERMS: Set<String> = setOf(
        HealthPermission.getReadPermission(StepsRecord::class),
        HealthPermission.getReadPermission(HeartRateRecord::class),
        HealthPermission.getReadPermission(RestingHeartRateRecord::class),
        HealthPermission.getReadPermission(SleepSessionRecord::class),
        HealthPermission.getReadPermission(ExerciseSessionRecord::class),
        HealthPermission.getReadPermission(TotalCaloriesBurnedRecord::class),
        HealthPermission.getReadPermission(ActiveCaloriesBurnedRecord::class),
        HealthPermission.getReadPermission(DistanceRecord::class),
    )
    const val BACKGROUND = HealthPermission.PERMISSION_READ_HEALTH_DATA_IN_BACKGROUND

    fun status(ctx: Context): Int = HealthConnectClient.getSdkStatus(ctx)
    fun available(ctx: Context) = status(ctx) == HealthConnectClient.SDK_AVAILABLE

    private fun client(ctx: Context) = HealthConnectClient.getOrCreate(ctx)

    suspend fun granted(ctx: Context): Set<String> =
        if (!available(ctx)) emptySet() else runCatching { client(ctx).permissionController.getGrantedPermissions() }.getOrDefault(emptySet())

    /** what to ask for: the data, plus background reading where this Health Connect has it */
    suspend fun wanted(ctx: Context): Set<String> {
        val bg = runCatching {
            client(ctx).features.getFeatureStatus(HealthConnectFeatures.FEATURE_READ_HEALTH_DATA_IN_BACKGROUND) ==
                HealthConnectFeatures.FEATURE_STATUS_AVAILABLE
        }.getOrDefault(false)
        return if (bg) PERMS + BACKGROUND else PERMS
    }

    private val TYPES = mapOf(
        ExerciseSessionRecord.EXERCISE_TYPE_RUNNING to "Run",
        ExerciseSessionRecord.EXERCISE_TYPE_RUNNING_TREADMILL to "Treadmill",
        ExerciseSessionRecord.EXERCISE_TYPE_WALKING to "Walk",
        ExerciseSessionRecord.EXERCISE_TYPE_HIKING to "Hike",
        ExerciseSessionRecord.EXERCISE_TYPE_BIKING to "Cycle",
        ExerciseSessionRecord.EXERCISE_TYPE_BIKING_STATIONARY to "Bike",
        ExerciseSessionRecord.EXERCISE_TYPE_STRENGTH_TRAINING to "Strength",
        ExerciseSessionRecord.EXERCISE_TYPE_WEIGHTLIFTING to "Weights",
        ExerciseSessionRecord.EXERCISE_TYPE_CALISTHENICS to "Calisthenics",
        ExerciseSessionRecord.EXERCISE_TYPE_HIGH_INTENSITY_INTERVAL_TRAINING to "HIIT",
        ExerciseSessionRecord.EXERCISE_TYPE_YOGA to "Yoga",
        ExerciseSessionRecord.EXERCISE_TYPE_PILATES to "Pilates",
        ExerciseSessionRecord.EXERCISE_TYPE_SWIMMING_POOL to "Swim",
        ExerciseSessionRecord.EXERCISE_TYPE_SWIMMING_OPEN_WATER to "Swim",
        ExerciseSessionRecord.EXERCISE_TYPE_BASKETBALL to "Basketball",
        ExerciseSessionRecord.EXERCISE_TYPE_SOCCER to "Football",
        ExerciseSessionRecord.EXERCISE_TYPE_BADMINTON to "Badminton",
        ExerciseSessionRecord.EXERCISE_TYPE_TENNIS to "Tennis",
        ExerciseSessionRecord.EXERCISE_TYPE_ELLIPTICAL to "Elliptical",
        ExerciseSessionRecord.EXERCISE_TYPE_ROWING_MACHINE to "Rowing",
        ExerciseSessionRecord.EXERCISE_TYPE_STAIR_CLIMBING to "Stairs",
        ExerciseSessionRecord.EXERCISE_TYPE_DANCING to "Dance",
        ExerciseSessionRecord.EXERCISE_TYPE_STRETCHING to "Stretch",
    )

    /** the last `days` days (today included), only with what was granted */
    suspend fun read(ctx: Context, days: Int = 7): List<HealthDay> {
        if (!available(ctx)) return emptyList()
        val c = client(ctx)
        val g = granted(ctx)
        fun has(r: kotlin.reflect.KClass<out androidx.health.connect.client.records.Record>) = HealthPermission.getReadPermission(r) in g
        if (g.intersect(PERMS).isEmpty()) return emptyList()
        val zone = ZoneId.systemDefault()
        val today = LocalDate.now(zone)
        val out = mutableListOf<HealthDay>()
        val from = today.minusDays(days - 1L).atStartOfDay(zone).toInstant()
        val to = today.plusDays(1).atStartOfDay(zone).toInstant()
        // sleep sessions from the evening before the first day
        val sleeps = if (has(SleepSessionRecord::class)) runCatching {
            c.readRecords(ReadRecordsRequest(SleepSessionRecord::class, TimeRangeFilter.between(from.minus(Duration.ofHours(18)), to))).records
        }.getOrDefault(emptyList()) else emptyList()
        val sessions = if (has(ExerciseSessionRecord::class)) runCatching {
            c.readRecords(ReadRecordsRequest(ExerciseSessionRecord::class, TimeRangeFilter.between(from, to))).records
        }.getOrDefault(emptyList()) else emptyList()
        val rests = if (has(RestingHeartRateRecord::class)) runCatching {
            c.readRecords(ReadRecordsRequest(RestingHeartRateRecord::class, TimeRangeFilter.between(from, to))).records
        }.getOrDefault(emptyList()) else emptyList()
        for (k in 0 until days) {
            val day = today.minusDays(k.toLong())
            val s = day.atStartOfDay(zone).toInstant()
            val e = day.plusDays(1).atStartOfDay(zone).toInstant()
            val metrics = buildSet {
                if (has(StepsRecord::class)) add(StepsRecord.COUNT_TOTAL)
                if (has(HeartRateRecord::class)) { add(HeartRateRecord.BPM_AVG); add(HeartRateRecord.BPM_MIN); add(HeartRateRecord.BPM_MAX) }
                if (has(TotalCaloriesBurnedRecord::class)) add(TotalCaloriesBurnedRecord.ENERGY_TOTAL)
                if (has(DistanceRecord::class)) add(DistanceRecord.DISTANCE_TOTAL)
            }
            val agg = if (metrics.isEmpty()) null else runCatching { c.aggregate(AggregateRequest(metrics, TimeRangeFilter.between(s, e))) }.getOrNull()
            // sleep: sessions that ended this day
            val sl = sleeps.filter { !it.endTime.isBefore(s) && it.endTime.isBefore(e) }
            var deep = 0L; var rem = 0L; var light = 0L; var awake = 0L; var total = 0L
            for (x in sl) {
                total += Duration.between(x.startTime, x.endTime).toMinutes()
                for (st in x.stages) {
                    val m = Duration.between(st.startTime, st.endTime).toMinutes()
                    when (st.stage) {
                        SleepSessionRecord.STAGE_TYPE_DEEP -> deep += m
                        SleepSessionRecord.STAGE_TYPE_REM -> rem += m
                        SleepSessionRecord.STAGE_TYPE_LIGHT, SleepSessionRecord.STAGE_TYPE_SLEEPING -> light += m
                        SleepSessionRecord.STAGE_TYPE_AWAKE, SleepSessionRecord.STAGE_TYPE_AWAKE_IN_BED, SleepSessionRecord.STAGE_TYPE_OUT_OF_BED -> awake += m
                    }
                }
            }
            val main = sl.maxByOrNull { Duration.between(it.startTime, it.endTime) }
            val rhr = rests.filter { !it.time.isBefore(s) && it.time.isBefore(e) }.maxByOrNull { it.time }?.beatsPerMinute?.toInt() ?: 0
            val ws = sessions.filter { !it.startTime.isBefore(s) && it.startTime.isBefore(e) }.map { x ->
                val kcal = if (has(ActiveCaloriesBurnedRecord::class)) runCatching {
                    c.aggregate(AggregateRequest(setOf(ActiveCaloriesBurnedRecord.ACTIVE_CALORIES_TOTAL), TimeRangeFilter.between(x.startTime, x.endTime)))[ActiveCaloriesBurnedRecord.ACTIVE_CALORIES_TOTAL]?.inKilocalories?.toInt()
                }.getOrNull() ?: 0 else 0
                Workout(x.title?.takeIf { it.isNotBlank() } ?: TYPES[x.exerciseType] ?: "Workout",
                    Duration.between(x.startTime, x.endTime).toMinutes().toInt(), kcal, x.startTime.epochSecond)
            }
            out += HealthDay(
                day = day,
                steps = agg?.get(StepsRecord.COUNT_TOTAL) ?: 0,
                sleepMin = (total - awake).coerceAtLeast(0).toInt(),
                sleepStart = main?.startTime?.epochSecond ?: 0,
                sleepEnd = main?.endTime?.epochSecond ?: 0,
                deep = deep.toInt(), rem = rem.toInt(), light = light.toInt(), awake = awake.toInt(),
                rhr = rhr,
                hrAvg = agg?.get(HeartRateRecord.BPM_AVG)?.toInt() ?: 0,
                hrMin = agg?.get(HeartRateRecord.BPM_MIN)?.toInt() ?: 0,
                hrMax = agg?.get(HeartRateRecord.BPM_MAX)?.toInt() ?: 0,
                kcal = agg?.get(TotalCaloriesBurnedRecord.ENERGY_TOTAL)?.inKilocalories?.toInt() ?: 0,
                distanceM = agg?.get(DistanceRecord.DISTANCE_TOTAL)?.inMeters?.toInt() ?: 0,
                workouts = ws,
            )
        }
        return out.sortedBy { it.day }
    }
}
