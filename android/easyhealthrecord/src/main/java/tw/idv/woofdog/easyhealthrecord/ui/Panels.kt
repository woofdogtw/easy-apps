// The panels that the menu opens on the right, like the desktop version.
package tw.idv.woofdog.easyhealthrecord.ui

import android.content.ActivityNotFoundException
import android.content.Intent
import androidx.appcompat.app.AppCompatDelegate
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.core.net.toUri
import androidx.core.os.LocaleListCompat
import com.mikepenz.aboutlibraries.ui.compose.android.produceLibraries
import com.mikepenz.aboutlibraries.ui.compose.m3.LibrariesContainer
import com.mikepenz.aboutlibraries.ui.compose.variant.LibraryDetailMode
import tw.idv.woofdog.easyhealthrecord.AUTHOR
import tw.idv.woofdog.easyhealthrecord.AppModel
import tw.idv.woofdog.easyhealthrecord.Appearance
import tw.idv.woofdog.easyhealthrecord.MAIL
import tw.idv.woofdog.easyhealthrecord.Panel
import tw.idv.woofdog.easyhealthrecord.R
import tw.idv.woofdog.easyhealthrecord.WEBSITE
import tw.idv.woofdog.easyhealthrecord.tr

@Composable
private fun Heading(text: String) {
    Text(text, Modifier.padding(top = 6.dp), fontSize = 14.sp, fontWeight = FontWeight.SemiBold)
}

@Composable
fun LookPanel(model: AppModel) {
    SidePanel(stringResource(R.string.app_look), { model.panel = null }) {
        Heading(stringResource(R.string.look_language))
        // Android keeps the language of each app; it also shows in the settings of the system.
        var language by remember {
            mutableStateOf(AppCompatDelegate.getApplicationLocales().toLanguageTags())
        }
        Column {
            for ((tag, label) in
                listOf(
                    "" to stringResource(R.string.look_system),
                    "en" to stringResource(R.string.look_english),
                    "zh-CN" to stringResource(R.string.look_simplified_chinese),
                    "zh-TW" to stringResource(R.string.look_traditional_chinese),
                )) {
                RadioRow(
                    language == tag,
                    {
                        language = tag
                        AppCompatDelegate.setApplicationLocales(
                            LocaleListCompat.forLanguageTags(tag),
                        )
                    },
                    label,
                )
            }
        }
        Heading(stringResource(R.string.look_appearance))
        Column {
            for ((appearance, label) in
                listOf(
                    Appearance.SYSTEM to R.string.look_system,
                    Appearance.LIGHT to R.string.look_light,
                    Appearance.DARK to R.string.look_dark,
                )) {
                RadioRow(
                    model.settings.appearance == appearance,
                    {
                        model.updateSettings { it.copy(appearance = appearance) }
                    },
                    stringResource(label),
                )
            }
        }
    }
}

@Composable
fun AboutPanel(model: AppModel) {
    val context = LocalContext.current
    val open = { uri: String ->
        try {
            context.startActivity(Intent(Intent.ACTION_VIEW, uri.toUri()))
        } catch (_: ActivityNotFoundException) {}
    }
    SidePanel(stringResource(R.string.app_about), { model.panel = null }) {
        Column(
            Modifier.fillMaxWidth().padding(top = 10.dp),
            horizontalAlignment = Alignment.CenterHorizontally,
            verticalArrangement = Arrangement.spacedBy(6.dp),
        ) {
            Logo(64.dp)
            val name = stringResource(R.string.app_name)
            Text(name, fontSize = 24.sp, fontWeight = FontWeight.Bold)
            Text(tr(R.string.app_version, "version" to versionName()))
            Text("Copyright \u00a9 2014-2026 $AUTHOR")
            Text(tr(R.string.app_about_text, "name" to name), Modifier.padding(vertical = 8.dp))
            TextButton({ open(WEBSITE) }) {
                Text(stringResource(R.string.app_website), color = palette.link)
            }
            TextButton({ open("mailto:$MAIL") }) {
                Text(stringResource(R.string.app_mail), color = palette.link)
            }
            TextButton({ model.panel = Panel.LICENSES }) {
                Text(stringResource(R.string.app_licenses), color = palette.link)
            }
        }
    }
}

/** The licenses of the libraries and icons in the program, which their licenses ask to show. */
@Composable
fun LicensesPanel(model: AppModel) {
    SidePanel(
        stringResource(R.string.app_licenses),
        { model.panel = Panel.ABOUT },
        scroll = false,
    ) {
        val libraries by produceLibraries(R.raw.aboutlibraries)
        // Tapping a library shows the texts of its licenses here; some licenses ask for that.
        LibrariesContainer(
            libraries,
            Modifier.fillMaxSize(),
            detailMode = LibraryDetailMode.Dialog,
            licenseDialogConfirmText = stringResource(R.string.button_close),
        )
    }
}
