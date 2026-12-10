package zenko.core

import java.io.File
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue
import org.json.JSONObject

class CryptoTest {
    private val key = ByteArray(32) { it.toByte() }
    private val nonce = byteArrayOf(9, 8, 7, 6, 5, 4, 3, 2, 1, 0, 1, 2)
    /** same text as RUST_REWRITE/crates/zenko-desktop/tests/phone.rs VECTOR_PLAIN */
    private val plain = """{"t":"agenda","hello":"Kon! Kon! 稲荷"}"""

    private fun res(name: String) = javaClass.getResource("/$name")!!.readText().trim()

    @Test
    fun opensTheDesktopsVector() {
        val j = Crypto.open(key, res("vector_rust.txt"))
        assertNotNull(j)
        assertEquals("Kon! Kon! 稲荷", j.getString("hello"))
    }

    @Test
    fun ownVectorIsStable() {
        val s = Crypto.sealWith(key, nonce, plain.toByteArray())
        System.getenv("ZK_WRITE_VECTOR")?.let { File(it).writeText(s + "\n") }
        assertEquals(res("vector_kotlin.txt"), s)
        assertEquals("agenda", Crypto.open(key, s)!!.getString("t"))
    }

    @Test
    fun rejectsWrongKeyAndJunk() {
        val s = Crypto.seal(key, JSONObject().put("a", 1))
        assertEquals(1, Crypto.open(key, s)!!.getInt("a"))
        val k2 = key.copyOf().also { it[0] = 1 }
        assertNull(Crypto.open(k2, s))
        assertNull(Crypto.open(key, "hello"))
        assertNull(Crypto.open(key, "z1.AAAA"))
        val big = JSONObject().put("x", "y".repeat(200000))
        assertEquals(200000, Crypto.open(key, Crypto.seal(key, big))!!.getString("x").length)
    }

    @Test
    fun pairingCode() {
        // made by phone.rs pair_code for topic "zkABCDEFGHIJ", key 0..31, name "Anya", gemini "AIza"
        val j = JSONObject().put("v", 1).put("t", "zkABCDEFGHIJ").put("k", Crypto.b64(key)).put("n", "Anya").put("g", "AIza")
        val p = Pairing.parse("ZENKO1:" + Crypto.b64(j.toString().toByteArray()))
        assertNotNull(p)
        assertEquals("zkABCDEFGHIJd", p.toPhone)
        assertEquals("zkABCDEFGHIJp", p.fromPhone)
        assertEquals("AIza", p.geminiKey)
        assertTrue(p.key.contentEquals(key))
        assertNull(Pairing.parse("hello"))
        assertNull(Pairing.parse("ZENKO1:" + Crypto.b64(j.put("t", "bad topic!").toString().toByteArray())))
    }
}
