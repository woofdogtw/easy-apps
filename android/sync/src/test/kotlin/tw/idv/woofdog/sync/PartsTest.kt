// The small parts, ported from the tests in rust/crates/sync.
package tw.idv.woofdog.sync

import kotlinx.serialization.json.Json
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Assert.fail
import org.junit.Test

class PartsTest {
    @Test
    fun explainsRefusals() {
        fun refused(status: Int, body: String) = refusal(status, body.toByteArray())
        assertTrue(refused(400, """{"error": "invalid_grant"}""") is SyncException.LoggedOut)
        val expired = """{"error": {"code": "InvalidAuthenticationToken", "message": "x"}}"""
        assertTrue(refused(401, expired) is SyncException.LoggedOut)
        val client = """{"error": "invalid_client", "error_description": "Wrong.\r\nTrace: 1"}"""
        assertEquals(
            "401 Unauthorized Wrong.",
            (refused(401, client) as SyncException.Refused).error,
        )
        val full = """{"error": {"code": 403, "errors": [{"reason": "storageQuotaExceeded"}]}}"""
        assertTrue(refused(403, full) is SyncException.Full)
        assertTrue(refused(507, "") is SyncException.Full)
        val disabled = """{"error": {"code": 403, "message": "The API is disabled."}}"""
        val text = (refused(403, disabled) as SyncException.Refused).error
        assertEquals("403 Forbidden The API is disabled.", text)
        assertEquals("502 Bad Gateway", (refused(502, "<html>") as SyncException.Refused).error)
    }

    @Test
    fun onlyAcceptsItsOwnLoginResult() {
        val redirect = "http://127.0.0.1:4000"
        fun result(path: String) = OAuth.codeOf("$redirect$path", redirect, "s")
        assertEquals("4/a", result("/?state=s&code=4%2Fa"))
        try {
            result("/?error=access_denied&state=s")
            fail()
        } catch (_: SyncException.Denied) {}
        try {
            result("/?error=x&error_description=a+b&state=s")
            fail()
        } catch (e: SyncException.Refused) {
            assertEquals("a b", e.error)
        }
        for (other in
            listOf(
                "/",
                "/?code=a",
                "/?state=other&code=a",
                "/favicon.ico?state=s&code=a",
                "/?state=s",
            )) {
            assertNull(other, result(other))
        }
    }

    @Test
    fun recognizesListedNames() {
        for (listed in listOf("a.db", "a.db\r", "./a.db", "/home/me/a.db", "C:\\x\\a.db")) {
            assertTrue(listed, isName(listed, "a.db"))
        }
        assertFalse(isName("aa.db", "a.db"))
        assertFalse(isName(".a.db", "a.db"))
        assertEquals(listOf("a", "b c", "d"), folders(" /a/./b c\\..\\d/"))
    }

    @Test
    fun formatsFingerprints() {
        val text = fingerprint("abc".toByteArray())
        assertTrue(text.startsWith("BA:78:16:BF:"))
        assertEquals(32 * 3 - 1, text.length)
        assertEquals(
            "SHA256:ungWv48Bz+pBQUDeXa4iI7ADYaOWF3qctBD/YfIAFa0",
            hostKeyFingerprint("abc".toByteArray()),
        )
    }

    @Test
    fun readsTheSettingsOfTheDesktopVersion() {
        val desktop =
            """
            {"method": "sftp", "ftp": {"host": "h", "port": 990, "tls": "implicit", "user": "u",
             "folder": "f"}, "sftp": {"host": "s", "port": 2222, "user": "me", "key": null,
             "folder": "/data/"}, "google": {"account": {"id": "1", "name": "a@b"}, "folder": "g"},
             "onedrive": {}, "secrets": "keyring"}
            """
        val config = Config.fromJson(Json.parseToJsonElement(desktop))
        assertEquals(Method.SFTP, config.method)
        assertEquals(Ftp("h", 990, Tls.IMPLICIT, "u", "f"), config.ftp)
        assertEquals(Sftp("s", 2222, "me", null, "/data/"), config.sftp)
        assertEquals(Cloud(Account("1", "a@b"), "g"), config.google)
        assertEquals(Cloud(), config.onedrive)
        assertEquals("sftp://s:2222 me /data/home.db", config.location("home.db"))
        assertEquals("sftp://s:2222 me", config.secretName)
        assertEquals(config, Config.fromJson(config.toJson()))
        assertEquals(Config(), Config.fromJson(Json.parseToJsonElement("[1]")))
        val key = config.copy(sftp = config.sftp.copy(key = "/k"))
        assertEquals("key /k", key.secretName)
        assertFalse(key.needsSecret)
    }
}
