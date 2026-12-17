package dev.rosty.sync;

import java.util.ArrayList;
import java.util.List;

/**
 * Built-in themes in display order, fully materialized to match
 * {@code launcher/crates/core/src/theme.rs} exactly.
 */
public final class Presets {
    public static final String PRESET_CLASSIC = "classic";
    public static final String PRESET_DRACULA = "dracula";
    public static final String PRESET_TOKYO_NIGHT = "tokyo_night";
    public static final String PRESET_CATPPUCCIN_MOCHA = "catppuccin_mocha";
    public static final String PRESET_NORD = "nord";
    public static final String PRESET_OCEANIC = "oceanic";
    public static final String PRESET_ULTRAVIOLET = "ultraviolet";
    public static final String PRESET_PORCELAIN = "porcelain";
    public static final String PRESET_FRUTIGER_AERO = "frutiger_aero";
    public static final String PRESET_GLASS = "glass";

    /** All built-in preset ids in display order. */
    public static final List<String> PRESET_IDS = List.of(
            PRESET_CLASSIC,
            PRESET_DRACULA,
            PRESET_TOKYO_NIGHT,
            PRESET_CATPPUCCIN_MOCHA,
            PRESET_NORD,
            PRESET_OCEANIC,
            PRESET_ULTRAVIOLET,
            PRESET_PORCELAIN,
            PRESET_FRUTIGER_AERO,
            PRESET_GLASS
    );

    private Presets() {}

    /** The default theme (Classic, red-orange gradient). */
    public static Theme classic() {
        return builtin(PRESET_CLASSIC);
    }

    /** All built-in themes in display order. */
    public static List<Theme> builtinThemes() {
        List<Theme> out = new ArrayList<>(PRESET_IDS.size());
        for (String id : PRESET_IDS) {
            Theme theme = builtin(id);
            if (theme != null) {
                out.add(theme);
            }
        }
        return out;
    }

    /** Look up a built-in theme by preset id (or by theme id). */
    public static Theme builtin(String id) {
        if (id == null) {
            return null;
        }
        return switch (id) {
            case PRESET_CLASSIC -> new Theme(
                    PRESET_CLASSIC,
                    "Classic",
                    PRESET_CLASSIC,
                    new ThemeColors(
                            "#000000",
                            "#0B0B0D",
                            "#141416",
                            "#1E1E22",
                            "#FFFFFF",
                            "#A1A1AA",
                            "#29292E",
                            "#F01425",
                            "#FF7A18",
                            "#232327",
                            "#F01425",
                            "#F01425",
                            "#22C55E",
                            "#F59E0B",
                            "#EF4444"
                    )
            );
            case PRESET_DRACULA -> new Theme(
                    PRESET_DRACULA,
                    "Dracula",
                    PRESET_DRACULA,
                    new ThemeColors(
                            "#282A36",
                            "#21222C",
                            "#282A36",
                            "#343746",
                            "#F8F8F2",
                            "#6272A4",
                            "#44475A",
                            "#BD93F9",
                            "#FF79C6",
                            "#343746",
                            "#BD93F9",
                            "#BD93F9",
                            "#50FA7B",
                            "#F1FA8C",
                            "#FF5555"
                    )
            );
            case PRESET_TOKYO_NIGHT -> new Theme(
                    PRESET_TOKYO_NIGHT,
                    "Tokyo Night",
                    PRESET_TOKYO_NIGHT,
                    new ThemeColors(
                            "#1A1B26",
                            "#16161E",
                            "#24283B",
                            "#2F3448",
                            "#C0CAF5",
                            "#565F89",
                            "#414868",
                            "#7AA2F7",
                            "#BB9AF7",
                            "#2F3448",
                            "#7AA2F7",
                            "#7AA2F7",
                            "#9ECE6A",
                            "#E0AF68",
                            "#F7768E"
                    )
            );
            case PRESET_CATPPUCCIN_MOCHA -> new Theme(
                    PRESET_CATPPUCCIN_MOCHA,
                    "Catppuccin Mocha",
                    PRESET_CATPPUCCIN_MOCHA,
                    new ThemeColors(
                            "#1E1E2E",
                            "#181825",
                            "#313244",
                            "#45475A",
                            "#CDD6F4",
                            "#6C7086",
                            "#45475A",
                            "#CBA6F7",
                            "#F5C2E7",
                            "#45475A",
                            "#CBA6F7",
                            "#CBA6F7",
                            "#A6E3A1",
                            "#F9E2AF",
                            "#F38BA8"
                    )
            );
            case PRESET_NORD -> new Theme(
                    PRESET_NORD,
                    "Nord",
                    PRESET_NORD,
                    new ThemeColors(
                            "#2E3440",
                            "#272C36",
                            "#3B4252",
                            "#434C5E",
                            "#ECEFF4",
                            "#81A1C1",
                            "#4C566A",
                            "#88C0D0",
                            "#81A1C1",
                            "#434C5E",
                            "#88C0D0",
                            "#88C0D0",
                            "#A3BE8C",
                            "#EBCB8B",
                            "#BF616A"
                    )
            );
            case PRESET_OCEANIC -> new Theme(
                    PRESET_OCEANIC,
                    "Oceanic",
                    PRESET_OCEANIC,
                    new ThemeColors(
                            "#071B26",
                            "#06141C",
                            "#102B3A",
                            "#17374A",
                            "#EAFBFF",
                            "#7FA8B8",
                            "#1C4152",
                            "#00C2C7",
                            "#3A82FF",
                            "#17374A",
                            "#00C2C7",
                            "#00C2C7",
                            "#4CDBC4",
                            "#F7B733",
                            "#FF5D5D"
                    )
            );
            case PRESET_ULTRAVIOLET -> new Theme(
                    PRESET_ULTRAVIOLET,
                    "Ultraviolet",
                    PRESET_ULTRAVIOLET,
                    new ThemeColors(
                            "#100B1C",
                            "#0C0815",
                            "#211632",
                            "#2C1F45",
                            "#F5EDFF",
                            "#9D86C4",
                            "#32204D",
                            "#8B5CF6",
                            "#D946EF",
                            "#2C1F45",
                            "#8B5CF6",
                            "#8B5CF6",
                            "#22C55E",
                            "#F59E0B",
                            "#EF4444"
                    )
            );
            case PRESET_PORCELAIN -> new Theme(
                    PRESET_PORCELAIN,
                    "Porcelain",
                    PRESET_PORCELAIN,
                    new ThemeColors(
                            "#F5F3EF",
                            "#ECEAE4",
                            "#FFFFFF",
                            "#FAF9F7",
                            "#242424",
                            "#6E6A63",
                            "#E3E0D8",
                            "#C54B32",
                            "#EA7635",
                            "#FAF9F7",
                            "#C54B32",
                            "#C54B32",
                            "#16A34A",
                            "#D97706",
                            "#DC2626"
                    )
            );
            case PRESET_FRUTIGER_AERO -> new Theme(
                    PRESET_FRUTIGER_AERO,
                    "Frutiger Aero",
                    PRESET_FRUTIGER_AERO,
                    new ThemeColors(
                            "#BDE3F5",
                            "#D8EEF8",
                            "#EAF6FB",
                            "#FFFFFF",
                            "#0B3B54",
                            "#4A7285",
                            "#A8D4E8",
                            "#3FA9F5",
                            "#7FE0C3",
                            "#D2EEFA",
                            "#0B8ED0",
                            "#3FA9F5",
                            "#0E6B34",
                            "#7A4D00",
                            "#B91C1C"
                    )
            );
            case PRESET_GLASS -> new Theme(
                    PRESET_GLASS,
                    "Glass",
                    PRESET_GLASS,
                    new ThemeColors(
                            "#0F1117",
                            "#161A24",
                            "#1C2230",
                            "#242B3D",
                            "#F4F6FB",
                            "#9AA5B8",
                            "#2E3648",
                            "#5EEAD4",
                            "#818CF8",
                            "#242B3D",
                            "#5EEAD4",
                            "#5EEAD4",
                            "#4ADE80",
                            "#FBBF24",
                            "#F87171"
                    )
            );
            default -> null;
        };
    }
}
