package zenko.core

import java.io.ByteArrayOutputStream
import java.security.SecureRandom
import java.util.Base64
import java.util.zip.Deflater
import java.util.zip.Inflater
import javax.crypto.Cipher
import javax.crypto.spec.GCMParameterSpec
import javax.crypto.spec.SecretKeySpec
import org.json.JSONObject

/**
 * The sealed message format shared with the desktop (RUST_REWRITE/.../src/phone.rs):
 * "z1." + base64url(nonce[12] | AES-256-GCM(raw deflate(JSON), aad "zenko1")).
 */
object Crypto {
    private val AAD = "zenko1".toByteArray()
    private val b64e = Base64.getUrlEncoder().withoutPadding()
    private val b64d = Base64.getUrlDecoder()
    private val rng = SecureRandom()

    fun b64(bytes: ByteArray): String = b64e.encodeToString(bytes)
    fun unb64(s: String): ByteArray = b64d.decode(s.trim().trimEnd('='))

    fun deflate(data: ByteArray): ByteArray {
        val d = Deflater(7, true)
        d.setInput(data)
        d.finish()
        val out = ByteArrayOutputStream()
        val buf = ByteArray(4096)
        while (!d.finished()) out.write(buf, 0, d.deflate(buf))
        d.end()
        return out.toByteArray()
    }

    fun inflate(data: ByteArray, limit: Int = 1 shl 20): ByteArray {
        // raw inflate wants one spare byte after the stream
        val inf = Inflater(true)
        inf.setInput(data + byteArrayOf(0))
        val out = ByteArrayOutputStream()
        val buf = ByteArray(4096)
        while (!inf.finished()) {
            val n = inf.inflate(buf)
            if (n == 0 && (inf.needsInput() || inf.needsDictionary())) break
            out.write(buf, 0, n)
            if (out.size() > limit) throw IllegalStateException("too big")
        }
        inf.end()
        return out.toByteArray()
    }

    fun sealWith(key: ByteArray, nonce: ByteArray, plain: ByteArray): String {
        val c = Cipher.getInstance("AES/GCM/NoPadding")
        c.init(Cipher.ENCRYPT_MODE, SecretKeySpec(key, "AES"), GCMParameterSpec(128, nonce))
        c.updateAAD(AAD)
        val ct = c.doFinal(deflate(plain))
        return "z1." + b64(nonce + ct)
    }

    fun seal(key: ByteArray, json: JSONObject): String {
        val n = ByteArray(12).also { rng.nextBytes(it) }
        return sealWith(key, n, json.toString().toByteArray())
    }

    /** null when it isn't ours (wrong key, damaged, someone else's text) */
    fun openBytes(key: ByteArray, s: String): ByteArray? = try {
        val t = s.trim()
        if (!t.startsWith("z1.")) null else {
            val raw = unb64(t.substring(3))
            if (raw.size < 28) null else {
                val c = Cipher.getInstance("AES/GCM/NoPadding")
                c.init(Cipher.DECRYPT_MODE, SecretKeySpec(key, "AES"), GCMParameterSpec(128, raw, 0, 12))
                c.updateAAD(AAD)
                inflate(c.doFinal(raw, 12, raw.size - 12))
            }
        }
    } catch (e: Exception) {
        null
    }

    fun open(key: ByteArray, s: String): JSONObject? = openBytes(key, s)?.let {
        try { JSONObject(String(it)) } catch (e: Exception) { null }
    }
}

/** what the laptop's pairing QR code holds */
data class Pairing(val topic: String, val key: ByteArray, val name: String, val geminiKey: String, val model: String) {
    val toPhone get() = topic + "d"
    val fromPhone get() = topic + "p"

    companion object {
        fun parse(code: String): Pairing? = try {
            val t = code.trim()
            val body = t.substringAfter("ZENKO1:", "")
            if (body.isEmpty()) null else {
                val j = JSONObject(String(Crypto.unb64(body)))
                val key = Crypto.unb64(j.getString("k"))
                val topic = j.getString("t")
                if (key.size != 32 || !Regex("[A-Za-z0-9_-]{8,60}").matches(topic)) null
                else Pairing(topic, key, j.optString("n"), j.optString("g"), j.optString("m"))
            }
        } catch (e: Exception) {
            null
        }
    }

    override fun equals(other: Any?) = other is Pairing && other.topic == topic && other.key.contentEquals(key)
    override fun hashCode() = topic.hashCode()
}
