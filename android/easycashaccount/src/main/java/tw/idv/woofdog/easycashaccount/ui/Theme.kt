// The colors of the desktop version: gpui-component's Default Light and Default Dark.
package tw.idv.woofdog.easycashaccount.ui

import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.material3.LocalContentColor
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.graphics.Color
import tw.idv.woofdog.easycashaccount.Appearance

@Immutable
data class Palette(
    val background: Color,
    val foreground: Color,
    val border: Color,
    /** Headers and other quiet areas. */
    val muted: Color,
    val mutedForeground: Color,
    /** A row while it is pressed. */
    val accent: Color,
    val primary: Color,
    val primaryForeground: Color,
    /** A selected row. */
    val active: Color,
    /** The top bar and the command bar. */
    val bar: Color,
    val danger: Color,
    val income: Color,
    val budget: Color,
    val warning: Color,
    val inputBorder: Color,
    val isDark: Boolean,
)

val LightPalette =
    Palette(
        background = Color(0xFFFFFFFF),
        foreground = Color(0xFF0A0A0A),
        border = Color(0xFFE5E5E5),
        muted = Color(0xFFF5F5F5),
        mutedForeground = Color(0xFF737373),
        accent = Color(0xFFF5F5F5),
        primary = Color(0xFF171717),
        primaryForeground = Color(0xFFFAFAFA),
        active = Color(0x66BFDBFE),
        bar = Color(0xFFF8F8F8),
        danger = Color(0xFFDC2626),
        income = Color(0xFF16A34A),
        budget = Color(0xFF2563EB),
        warning = Color(0xFFA16207),
        inputBorder = Color(0xFFD4D4D4),
        isDark = false,
    )

val DarkPalette =
    Palette(
        background = Color(0xFF0A0A0A),
        foreground = Color(0xFFFAFAFA),
        border = Color(0xFF262626),
        muted = Color(0xFF1C1C1C),
        mutedForeground = Color(0xFFA3A3A3),
        accent = Color(0xFF262626),
        primary = Color(0xFFFAFAFA),
        primaryForeground = Color(0xFF171717),
        active = Color(0x661E40AF),
        bar = Color(0xFF141414),
        danger = Color(0xFFF87171),
        income = Color(0xFF4ADE80),
        budget = Color(0xFF60A5FA),
        warning = Color(0xFFFACC15),
        inputBorder = Color(0xFF404040),
        isDark = true,
    )

val LocalPalette = staticCompositionLocalOf { LightPalette }

val palette: Palette
    @Composable get() = LocalPalette.current

@Composable
fun isDark(appearance: Appearance): Boolean =
    when (appearance) {
        Appearance.SYSTEM -> isSystemInDarkTheme()
        Appearance.LIGHT -> false
        Appearance.DARK -> true
    }

@Composable
fun AppTheme(dark: Boolean, content: @Composable () -> Unit) {
    val p = if (dark) DarkPalette else LightPalette
    val base = if (dark) darkColorScheme() else lightColorScheme()
    val scheme =
        base.copy(
            primary = p.primary,
            onPrimary = p.primaryForeground,
            primaryContainer = p.muted,
            onPrimaryContainer = p.foreground,
            secondary = p.primary,
            onSecondary = p.primaryForeground,
            secondaryContainer = p.primary,
            onSecondaryContainer = p.primaryForeground,
            tertiary = p.budget,
            background = p.background,
            onBackground = p.foreground,
            surface = p.background,
            onSurface = p.foreground,
            surfaceVariant = p.muted,
            onSurfaceVariant = p.mutedForeground,
            surfaceTint = Color.Transparent,
            surfaceContainerLowest = p.background,
            surfaceContainerLow = p.background,
            surfaceContainer = p.background,
            surfaceContainerHigh = p.background,
            surfaceContainerHighest = p.muted,
            surfaceBright = p.background,
            surfaceDim = p.muted,
            inverseSurface = if (dark) Color(0xFFF5F5F5) else Color(0xFF171717),
            inverseOnSurface = p.background,
            inversePrimary = p.budget,
            outline = p.inputBorder,
            outlineVariant = p.border,
            error = p.danger,
            onError = Color.White,
            scrim = Color(0x66000000),
        )
    CompositionLocalProvider(LocalPalette provides p) {
        MaterialTheme(colorScheme = scheme) {
            // The screens draw on their own backgrounds, not on a Surface that would set this.
            CompositionLocalProvider(LocalContentColor provides p.foreground, content = content)
        }
    }
}
