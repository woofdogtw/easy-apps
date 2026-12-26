package tw.idv.woofdog.easyhealthrecord

import android.graphics.Color
import android.os.Bundle
import androidx.activity.SystemBarStyle
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.activity.viewModels
import androidx.appcompat.app.AppCompatActivity
import androidx.compose.runtime.DisposableEffect
import tw.idv.woofdog.easyhealthrecord.ui.App
import tw.idv.woofdog.easyhealthrecord.ui.AppTheme
import tw.idv.woofdog.easyhealthrecord.ui.isDark

// AppCompat for the language of the app (AppCompatDelegate.setApplicationLocales).
class MainActivity : AppCompatActivity() {
    private val model: AppModel by viewModels()

    override fun onCreate(savedInstanceState: Bundle?) {
        enableEdgeToEdge()
        super.onCreate(savedInstanceState)
        setContent {
            val dark = isDark(model.settings.appearance)
            DisposableEffect(dark) {
                val bars =
                    if (dark) SystemBarStyle.dark(Color.TRANSPARENT)
                    else SystemBarStyle.light(Color.TRANSPARENT, Color.TRANSPARENT)
                enableEdgeToEdge(bars, bars)
                onDispose {}
            }
            AppTheme(dark) { App(model) }
        }
    }
}
