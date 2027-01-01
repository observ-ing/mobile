package ing.observ.app

import android.Manifest
import android.app.Application
import android.content.Context
import android.content.pm.PackageManager
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.graphics.Matrix
import android.location.LocationManager
import android.net.ConnectivityManager
import android.net.Network
import android.net.Uri
import android.util.Base64
import android.util.Base64OutputStream
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.core.content.ContextCompat
import androidx.core.location.LocationManagerCompat
import androidx.exifinterface.media.ExifInterface
import com.novi.serde.Bytes
import ing.observ.app.shared.CoreFfi
import ing.observ.app.types.DelayResult
import ing.observ.app.types.Effect
import ing.observ.app.types.Event
import ing.observ.app.types.FileOperation
import ing.observ.app.types.FileResult
import ing.observ.app.types.Fix
import ing.observ.app.types.HttpError
import ing.observ.app.types.HttpHeader
import ing.observ.app.types.HttpRequest
import ing.observ.app.types.HttpResponse
import ing.observ.app.types.HttpResult
import ing.observ.app.types.KeyValueError
import ing.observ.app.types.KeyValueOperation
import ing.observ.app.types.KeyValueResponse
import ing.observ.app.types.KeyValueResult
import ing.observ.app.types.LocationResult
import ing.observ.app.types.NewPhoto
import ing.observ.app.types.Request
import ing.observ.app.types.Requests
import ing.observ.app.types.Value
import ing.observ.app.types.ViewModel
import java.io.ByteArrayOutputStream
import java.io.File
import java.io.FileNotFoundException
import java.io.IOException
import java.io.InputStream
import java.net.HttpURLConnection
import java.net.SocketTimeoutException
import java.net.URL
import java.time.LocalDateTime
import java.time.OffsetDateTime
import java.time.ZoneId
import java.time.ZoneOffset
import java.time.format.DateTimeFormatter
import java.time.temporal.ChronoUnit
import java.util.UUID
import kotlin.coroutines.resume
import kotlinx.coroutines.CoroutineDispatcher
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.suspendCancellableCoroutine
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeoutOrNull
import org.json.JSONException
import org.json.JSONObject

/**
 * The observ.ing server, from the `observingUrl` Gradle property unless a
 * debug launch named another.
 */
val BASE_URL: String
    get() = LaunchArguments.url ?: BuildConfig.OBSERVING_URL

/**
 * The response body, empty if there is none. For an error status with no
 * body, `errorStream` is null and `inputStream` throws, which would make a
 * bare 401 look like a dropped connection.
 */
fun HttpURLConnection.responseBody(): ByteArray =
    (if (responseCode >= 400) errorStream else inputStream)?.use { it.readBytes() } ?: ByteArray(0)

/**
 * Owns the shared Rust core: sends it events, carries out the effects it asks
 * for, and publishes its view model to Compose. There is one for the whole
 * process (see [ObservingApp]), so work it starts, such as an upload, still
 * reports back after the activity finishes.
 */
class Core(application: Application) {
    private val ffi = CoreFfi()
    private val context: Context = application
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Main.immediate)
    private val preferences = application.getSharedPreferences("session", Context.MODE_PRIVATE)
    val photos = PhotoStore(application)
    private val storage = File(application.filesDir, "store").apply { mkdirs() }

    /**
     * Storage work runs one operation at a time, in the order the core asked
     * for it, so a newer save of a key can't overlap an older one or be
     * overwritten by it.
     */
    private val storageDispatcher = Dispatchers.IO.limitedParallelism(1)

    var view: ViewModel by mutableStateOf(ViewModel.bincodeDeserialize(ffi.view()))
        private set

    /** Bumped when a location request needs the permission prompt. */
    var locationPermissionNeeded by mutableStateOf(false)

    init {
        val connectivity = application.getSystemService(ConnectivityManager::class.java)
        // A launch that names a server brings its own session, if any; the
        // saved token is for the configured server.
        val token = LaunchArguments.token
            ?: preferences.getString(TOKEN, null)?.takeIf { LaunchArguments.url == null }
        update(
            Event.Started(
                token,
                connectivity.activeNetwork != null,
                BASE_URL,
                Uri.fromFile(photos.file("")).toString(),
            ),
        )
        // Registered for as long as the process lives, like the core itself.
        connectivity.registerDefaultNetworkCallback(object : ConnectivityManager.NetworkCallback() {
            override fun onAvailable(network: Network) = connectivityChanged(true)
            override fun onLost(network: Network) = connectivityChanged(false)
        })
    }

    private fun connectivityChanged(online: Boolean) {
        scope.launch {
            if (view.online != online) update(Event.ConnectivityChanged(online))
        }
    }

    fun update(event: Event) = handle(ffi.update(event.bincodeSerialize()))

    private fun handle(effects: ByteArray) {
        for (request in Requests.bincodeDeserialize(effects).value) process(request)
    }

    private fun process(request: Request) {
        when (val effect = request.effect) {
            is Effect.Render -> {
                val wasSignedIn = view.signedIn
                view = ViewModel.bincodeDeserialize(ffi.view())
                // The core signs out by itself when the server rejects the
                // token, so a stored one would only be rejected again. A
                // token from the launch is the one rejected, not the stored one.
                if (wasSignedIn && !view.signedIn && LaunchArguments.token == null) {
                    preferences.edit().remove(TOKEN).apply()
                }
            }
            is Effect.Http -> resolveAsync(request) { http(effect.value).bincodeSerialize() }
            is Effect.KeyValue -> resolveAsync(request, storageDispatcher) {
                keyValue(effect.value).bincodeSerialize()
            }
            is Effect.Location -> scope.launch {
                handle(ffi.resolve(request.id, currentLocation().bincodeSerialize()))
            }
            is Effect.File -> resolveAsync(request) { photos.perform(effect.value).bincodeSerialize() }
            is Effect.Delay -> scope.launch {
                delay(effect.value.millis.toLong())
                handle(ffi.resolve(request.id, DelayResult.ELAPSED.bincodeSerialize()))
            }
        }
    }

    /** Do blocking work off the main thread, then hand the result to the core on it. */
    private fun resolveAsync(
        request: Request,
        dispatcher: CoroutineDispatcher = Dispatchers.IO,
        work: () -> ByteArray,
    ) {
        scope.launch {
            val output = withContext(dispatcher) { work() }
            handle(ffi.resolve(request.id, output))
        }
    }

    fun signedIn(token: String) {
        preferences.edit().putString(TOKEN, token).apply()
        update(Event.SignedIn(token))
    }

    fun signOut() {
        preferences.edit().remove(TOKEN).apply()
        update(Event.SignedOut)
    }

    /** Create a draft from photos already in the photo store and return its id. */
    fun newDraft(photos: List<NewPhoto>, useDeviceLocation: Boolean): String {
        val id = UUID.randomUUID().toString()
        update(Event.NewDraft(id, Dates.now(), photos, useDeviceLocation))
        return id
    }

    private fun keyValue(operation: KeyValueOperation): KeyValueResult {
        fun file(key: String) = File(storage, key)
        fun read(key: String): Value =
            file(key).takeIf { it.exists() }?.let { Value.Bytes(it.readBytes().map(Byte::toUByte)) }
                ?: Value.None
        return try {
            val response = when (operation) {
                is KeyValueOperation.Get -> KeyValueResponse.Get(read(operation.key))
                is KeyValueOperation.Set -> {
                    val previous = read(operation.key)
                    val temporary = File(storage, operation.key + ".tmp")
                    temporary.writeBytes(operation.value.map(UByte::toByte).toByteArray())
                    if (!temporary.renameTo(file(operation.key))) {
                        throw IOException("Couldn't save ${operation.key}")
                    }
                    KeyValueResponse.Set(previous)
                }
                is KeyValueOperation.Delete -> {
                    val previous = read(operation.key)
                    file(operation.key).delete()
                    KeyValueResponse.Delete(previous)
                }
                is KeyValueOperation.Exists -> KeyValueResponse.Exists(file(operation.key).exists())
                is KeyValueOperation.ListKeys -> KeyValueResponse.ListKeys(
                    storage.list().orEmpty().filter { it.startsWith(operation.prefix) },
                    0UL,
                )
            }
            KeyValueResult.Ok(response)
        } catch (error: IOException) {
            KeyValueResult.Err(KeyValueError.Io(error.message ?: "Storage error"))
        }
    }

    private fun http(request: HttpRequest): HttpResult = try {
        val connection = URL(request.url).openConnection() as HttpURLConnection
        connection.requestMethod = request.method
        connection.connectTimeout = 15_000
        connection.readTimeout = 30_000
        request.headers.forEach { connection.setRequestProperty(it.name, it.value) }
        if (request.body.content.isNotEmpty()) {
            connection.doOutput = true
            connection.outputStream.use { it.write(request.body.content) }
        }
        val status = connection.responseCode
        val body = connection.responseBody()
        val headers = connection.headerFields.filterKeys { it != null }
            .flatMap { (name, values) -> values.map { HttpHeader(name, it) } }
        HttpResult.Ok(HttpResponse(status.toUShort(), headers, Bytes(body)))
    } catch (error: SocketTimeoutException) {
        HttpResult.Err(HttpError.Timeout)
    } catch (error: IOException) {
        HttpResult.Err(HttpError.Io(error.message ?: "Network error"))
    }

    private fun hasLocationPermission() = ContextCompat.checkSelfPermission(
        context, Manifest.permission.ACCESS_COARSE_LOCATION,
    ) == PackageManager.PERMISSION_GRANTED

    private var permissionWaiters = mutableListOf<(Boolean) -> Unit>()

    /** Called by the activity once the user has answered the permission prompt. */
    fun locationPermissionAnswered() {
        locationPermissionNeeded = false
        val granted = hasLocationPermission()
        permissionWaiters.also { permissionWaiters = mutableListOf() }.forEach { it(granted) }
    }

    /**
     * The device's position, for a map to move to, asking for permission
     * if the user hasn't been asked yet. Null if it can't be had.
     */
    suspend fun locate(): Fix? = (currentLocation() as? LocationResult.Fix)?.value

    private suspend fun currentLocation(): LocationResult {
        if (!hasLocationPermission()) {
            val granted = suspendCancellableCoroutine { continuation ->
                permissionWaiters.add { continuation.resume(it) }
                locationPermissionNeeded = true
            }
            if (!granted) return LocationResult.Unavailable
        }
        val manager = context.getSystemService(LocationManager::class.java)
        val providers = listOf(
            LocationManager.FUSED_PROVIDER, LocationManager.GPS_PROVIDER,
            LocationManager.NETWORK_PROVIDER,
        ).filter { it in manager.allProviders && manager.isProviderEnabled(it) }
        if (providers.isEmpty()) return LocationResult.Unavailable
        // Ask every provider and take the first fix: which one answers first
        // depends on the device and on whether it is indoors.
        val location = withTimeoutOrNull(20_000) {
            suspendCancellableCoroutine<android.location.Location?> { continuation ->
                var unanswered = providers.size
                val signal = android.os.CancellationSignal()
                continuation.invokeOnCancellation { signal.cancel() }
                for (provider in providers) {
                    try {
                        LocationManagerCompat.getCurrentLocation(
                            manager, provider, signal, ContextCompat.getMainExecutor(context),
                            androidx.core.util.Consumer<android.location.Location?> { fix ->
                                unanswered -= 1
                                if (continuation.isActive && (fix != null || unanswered == 0)) {
                                    continuation.resume(fix)
                                }
                            },
                        )
                    } catch (error: SecurityException) {
                        unanswered -= 1
                    }
                }
                if (unanswered == 0 && continuation.isActive) continuation.resume(null)
            }
        } ?: return LocationResult.Unavailable
        return LocationResult.Fix(
            Fix(
                location.latitude, location.longitude,
                if (location.hasAccuracy()) location.accuracy.toInt() else null,
            ),
        )
    }

    private companion object {
        const val TOKEN = "token"
    }
}

/**
 * Photos waiting to be uploaded, kept as JPEG files in app storage so they
 * survive until the occurrence reaches the server.
 */
class PhotoStore(private val context: Context) {
    private val directory = File(context.filesDir, "photos").apply { mkdirs() }

    fun file(path: String) = File(directory, path)

    /** A file the system camera can write a new photo into. */
    fun cameraFile(): File =
        File(context.cacheDir, "camera").apply { mkdirs() }.resolve("${UUID.randomUUID()}.jpg")

    /**
     * Copy an image into the store as a JPEG no larger than [MAX_PIXELS] on its
     * long edge, and report the location and capture time in its metadata.
     */
    fun save(source: Uri): NewPhoto? = try {
        val resolver = context.contentResolver
        val exif = resolver.openInputStream(source)?.use { ExifInterface(it) } ?: return null
        val upright = upright(exif, MAX_PIXELS) { resolver.openInputStream(source) } ?: return null
        val path = "${UUID.randomUUID()}.jpg"
        file(path).outputStream().use { upright.compress(Bitmap.CompressFormat.JPEG, 85, it) }
        val position = exif.latLong
        // The GPS's estimate of its horizontal error, when the camera kept it.
        val accuracy = exif.getAttributeDouble(ExifInterface.TAG_GPS_H_POSITIONING_ERROR, -1.0)
            .takeIf { position != null && it >= 0 }?.let { Math.round(it).toInt() }
        NewPhoto(path, position?.get(0), position?.get(1), accuracy, takenAt(exif))
    } catch (error: IOException) {
        null
    } catch (error: SecurityException) {
        // A photo shared by another app whose access has ended.
        null
    }

    /**
     * The image that [open] opens, turned the way [exif] says and no larger
     * than [maxPixels] on its long edge. Null if it isn't an image.
     */
    private fun upright(exif: ExifInterface, maxPixels: Int, open: () -> InputStream?): Bitmap? {
        val bounds = BitmapFactory.Options().apply { inJustDecodeBounds = true }
        open()?.use { BitmapFactory.decodeStream(it, null, bounds) }
        var sample = 1
        while (maxOf(bounds.outWidth, bounds.outHeight) / (sample * 2) >= maxPixels) sample *= 2
        val options = BitmapFactory.Options().apply { inSampleSize = sample }
        val decoded = open()?.use { BitmapFactory.decodeStream(it, null, options) } ?: return null
        // Sampling only halves the size, so finish the job by scaling.
        val scale = minOf(1f, maxPixels.toFloat() / maxOf(decoded.width, decoded.height))
        val matrix = Matrix().apply {
            postScale(scale, scale)
            postRotate(exif.rotationDegrees.toFloat())
        }
        return Bitmap.createBitmap(decoded, 0, 0, decoded.width, decoded.height, matrix, true)
    }

    /**
     * Whether Android hid where a photo was taken because the app can't access
     * photo locations. It zeroes the GPS position rather than removing it.
     */
    fun locationHidden(source: Uri): Boolean = try {
        val exif = context.contentResolver.openInputStream(source)?.use { ExifInterface(it) }
        listOf(ExifInterface.TAG_GPS_LATITUDE, ExifInterface.TAG_GPS_LONGITUDE)
            .map { exif?.getAttribute(it) }
            .all { it != null && it.split(",").all { part -> part.trim() == "0/1" } }
    } catch (error: IOException) {
        false
    } catch (error: SecurityException) {
        false
    }

    private fun takenAt(exif: ExifInterface): String? {
        val original = exif.getAttribute(ExifInterface.TAG_DATETIME_ORIGINAL) ?: return null
        return try {
            val local = LocalDateTime.parse(original, DateTimeFormatter.ofPattern("yyyy:MM:dd HH:mm:ss"))
            // EXIF times are local to where the photo was taken. Use the recorded
            // offset when there is one, else assume the device's time zone.
            val offset = exif.getAttribute(ExifInterface.TAG_OFFSET_TIME_ORIGINAL)
                ?.let { runCatching { ZoneOffset.of(it) }.getOrNull() }
            val moment = offset?.let { local.atOffset(it) }
                ?: local.atZone(ZoneId.systemDefault()).toOffsetDateTime()
            moment.format(DateTimeFormatter.ISO_OFFSET_DATE_TIME)
        } catch (error: Exception) {
            null
        }
    }

    fun perform(operation: FileOperation): FileResult = when (operation) {
        is FileOperation.Delete -> {
            operation.photoPaths.forEach { file(it).delete() }
            FileResult.Deleted
        }
        is FileOperation.Submit -> submit(operation)
        is FileOperation.SubmitPhoto -> submitPhoto(operation)
    }

    /**
     * Send the occurrence with its photos. The body is streamed, each photo
     * base64-encoded straight from its file, so a large upload never has to
     * fit in memory.
     */
    private fun submit(operation: FileOperation.Submit): FileResult = try {
        val photos = operation.photoPaths.map(::file)
        if (photos.any { !it.exists() }) {
            return FileResult.Unsendable("A photo is missing from this device.")
        }
        // Mark where the images go, then split the JSON around the mark.
        val marker = UUID.randomUUID().toString()
        val json = JSONObject(operation.json)
            .apply { if (photos.isNotEmpty()) put("images", marker) }
            .toString()
        val (before, after) = json.split("\"$marker\"").let {
            it[0].toByteArray() to it.getOrElse(1) { "" }.toByteArray()
        }
        val imageStart = "{\"data\":\"".toByteArray()
        val imageEnd = "\",\"mimeType\":\"image/jpeg\"}".toByteArray()
        val length = before.size + after.size + if (photos.isEmpty()) 0L else {
            // "[", the images with commas between them, and "]".
            photos.sumOf { 4 * ((it.length() + 2) / 3) + imageStart.size + imageEnd.size } +
                photos.size + 1
        }
        val connection =
            connect(operation.url, operation.method, operation.token, length, 180_000)
        connection.outputStream.buffered().use { out ->
            out.write(before)
            if (photos.isNotEmpty()) {
                out.write('['.code)
                photos.forEachIndexed { index, photo ->
                    if (index > 0) out.write(','.code)
                    out.write(imageStart)
                    Base64OutputStream(out, Base64.NO_WRAP or Base64.NO_CLOSE).use { encoder ->
                        photo.inputStream().use { it.copyTo(encoder) }
                    }
                    out.write(imageEnd)
                }
                out.write(']'.code)
            }
            out.write(after)
        }
        response(connection)
    } catch (error: JSONException) {
        FileResult.Unsendable("Invalid request")
    } catch (error: IOException) {
        FileResult.Failed(error.message ?: "Network error")
    }

    /** Send a photo, from the server or this device, shrunk to fit in memory. */
    private fun submitPhoto(operation: FileOperation.SubmitPhoto): FileResult {
        val source = Uri.parse(operation.photoUrl)
        val photo = try {
            if (source.scheme == "file") {
                File(source.path.orEmpty()).readBytes()
            } else {
                download(operation.photoUrl)
            }
        } catch (error: FileNotFoundException) {
            return FileResult.Unsendable("The photo is missing.")
        } catch (error: IOException) {
            return FileResult.Failed(error.message ?: "Network error")
        }
        return try {
            val image = upright(ExifInterface(photo.inputStream()), operation.maxPixels.toInt()) {
                photo.inputStream()
            } ?: return FileResult.Unsendable("The photo couldn't be read.")
            val jpeg = ByteArrayOutputStream()
                .also { image.compress(Bitmap.CompressFormat.JPEG, 85, it) }.toByteArray()
            val body = JSONObject(operation.json)
                .put("image", Base64.encodeToString(jpeg, Base64.NO_WRAP))
                .toString().toByteArray()
            val connection =
                connect(operation.url, "POST", operation.token, body.size.toLong(), 60_000)
            connection.outputStream.use { it.write(body) }
            response(connection)
        } catch (error: JSONException) {
            FileResult.Unsendable("Invalid request")
        } catch (error: IOException) {
            FileResult.Failed(error.message ?: "Network error")
        }
    }

    private fun download(url: String): ByteArray {
        val connection = URL(url).openConnection() as HttpURLConnection
        connection.connectTimeout = 15_000
        connection.readTimeout = 60_000
        return connection.inputStream.use { it.readBytes() }
    }

    /** A connection to send [length] bytes of JSON over. */
    private fun connect(
        url: String,
        method: String,
        token: String,
        length: Long,
        readTimeoutMillis: Int,
    ) = (URL(url).openConnection() as HttpURLConnection).apply {
        requestMethod = method
        connectTimeout = 15_000
        readTimeout = readTimeoutMillis
        setRequestProperty("Authorization", "Bearer $token")
        setRequestProperty("Content-Type", "application/json")
        doOutput = true
        setFixedLengthStreamingMode(length)
    }

    private fun response(connection: HttpURLConnection): FileResult {
        val status = connection.responseCode
        return FileResult.Response(status.toUShort(), connection.responseBody().decodeToString())
    }

    private companion object {
        const val MAX_PIXELS = 3000
    }
}

/** How far a location may be off, as shown beside it. */
object Accuracy {
    fun display(meters: Int): String =
        if (meters < 1000) "±$meters m" else "±%.1f km".format(meters / 1000.0)
}

object Dates {
    fun now(): String =
        OffsetDateTime.now().truncatedTo(ChronoUnit.SECONDS).format(DateTimeFormatter.ISO_OFFSET_DATE_TIME)

    /** Parse an event date, which is either a full timestamp or a bare day. */
    fun parse(text: String?): OffsetDateTime? {
        text ?: return null
        return runCatching { OffsetDateTime.parse(text) }.getOrNull()
            ?: runCatching {
                java.time.LocalDate.parse(text.take(10)).atStartOfDay(ZoneId.systemDefault())
                    .toOffsetDateTime()
            }.getOrNull()
    }

    fun display(text: String?): String? {
        val moment = parse(text)?.atZoneSameInstant(ZoneId.systemDefault()) ?: return null
        val style = java.time.format.FormatStyle.MEDIUM
        return if (text!!.length > 10) {
            moment.format(DateTimeFormatter.ofLocalizedDateTime(style, java.time.format.FormatStyle.SHORT))
        } else {
            moment.format(DateTimeFormatter.ofLocalizedDate(style))
        }
    }

    /**
     * A short date for grid cards: month and day, with the time when there
     * is one, this year ("Nov 12, 10:14 AM"); month, day and year, without
     * the time, for other years ("Sep 14, 2025").
     */
    fun short(text: String?): String? {
        val moment = parse(text)?.atZoneSameInstant(ZoneId.systemDefault()) ?: return null
        val skeleton = when {
            moment.year != java.time.LocalDate.now().year -> "MMMdyyyy"
            text!!.length > 10 -> "MMMdjmm"
            else -> "MMMd"
        }
        val locale = java.util.Locale.getDefault()
        val pattern = android.text.format.DateFormat.getBestDateTimePattern(locale, skeleton)
        return moment.format(DateTimeFormatter.ofPattern(pattern, locale))
    }
}
