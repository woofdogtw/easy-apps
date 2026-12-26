// Passwords and tokens, encrypted with a key that never leaves the Android Keystore.
package tw.idv.woofdog.easyvocabook

import android.content.Context
import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyProperties
import android.util.Base64
import java.security.KeyStore
import java.util.concurrent.ConcurrentHashMap
import javax.crypto.Cipher
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey
import javax.crypto.spec.GCMParameterSpec

private const val ALIAS = "sync-secrets"
private const val IV_SIZE = 12

/** Calls may block; use them in the background. */
class Secrets(context: Context) {
    private val prefs = context.getSharedPreferences("secrets", Context.MODE_PRIVATE)

    /** Entered for this run of the program only. */
    private val session = ConcurrentHashMap<String, String>()

    fun load(name: String): String? {
        session[name]?.let {
            return it
        }
        val stored = prefs.getString(name, null) ?: return null
        return try {
            decrypt(stored)
        } catch (_: Exception) {
            // The key is gone, for example after the data of the app was restored elsewhere.
            delete(name)
            null
        }
    }

    fun isStored(name: String) = prefs.contains(name)

    fun save(name: String, value: String) {
        if (!prefs.edit().putString(name, encrypt(value)).commit()) {
            throw java.io.IOException("cannot write the secrets")
        }
        session.remove(name)
    }

    fun delete(name: String) {
        prefs.edit().remove(name).commit()
        session.remove(name)
    }

    fun remember(name: String, value: String) {
        session[name] = value
    }

    /** After it was wrong. What is stored is still tried next time. */
    fun forget(name: String) {
        session.remove(name)
    }

    private fun key(): SecretKey {
        val store = KeyStore.getInstance("AndroidKeyStore").apply { load(null) }
        (store.getKey(ALIAS, null) as? SecretKey)?.let {
            return it
        }
        val generator = KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, "AndroidKeyStore")
        val purposes = KeyProperties.PURPOSE_ENCRYPT or KeyProperties.PURPOSE_DECRYPT
        generator.init(
            KeyGenParameterSpec.Builder(ALIAS, purposes)
                .setBlockModes(KeyProperties.BLOCK_MODE_GCM)
                .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
                .setKeySize(256)
                .build(),
        )
        return generator.generateKey()
    }

    private fun encrypt(value: String): String {
        val cipher = Cipher.getInstance("AES/GCM/NoPadding")
        cipher.init(Cipher.ENCRYPT_MODE, key())
        val sealed = cipher.iv + cipher.doFinal(value.toByteArray())
        return Base64.encodeToString(sealed, Base64.NO_WRAP)
    }

    private fun decrypt(stored: String): String {
        val sealed = Base64.decode(stored, Base64.NO_WRAP)
        val cipher = Cipher.getInstance("AES/GCM/NoPadding")
        val iv = GCMParameterSpec(128, sealed, 0, IV_SIZE)
        cipher.init(Cipher.DECRYPT_MODE, key(), iv)
        return cipher.doFinal(sealed, IV_SIZE, sealed.size - IV_SIZE).decodeToString()
    }
}
