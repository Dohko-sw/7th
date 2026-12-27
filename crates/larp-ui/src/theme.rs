#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Rgba {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl Rgba {
    pub const fn hex(v: u32) -> Self {
        Self {
            r: (v >> 16) as u8,
            g: (v >> 8) as u8,
            b: v as u8,
            a: 255,
        }
    }

    pub const fn with_alpha(self, a: u8) -> Self {
        Self { a, ..self }
    }

    pub fn alpha(self, a: f32) -> Self {
        Self {
            a: (a.clamp(0.0, 1.0) * 255.0).round() as u8,
            ..self
        }
    }

    pub const fn pack(self) -> u32 {
        self.r as u32 | (self.g as u32) << 8 | (self.b as u32) << 16 | (self.a as u32) << 24
    }

    pub const fn unpack(v: u32) -> Self {
        Self {
            r: v as u8,
            g: (v >> 8) as u8,
            b: (v >> 16) as u8,
            a: (v >> 24) as u8,
        }
    }

    pub fn mix_srgb(self, other: Rgba, t: f32) -> Rgba {
        let m = |a: u8, b: u8| (a as f32 + (b as f32 - a as f32) * t).round() as u8;
        Rgba {
            r: m(self.r, other.r),
            g: m(self.g, other.g),
            b: m(self.b, other.b),
            a: m(self.a, other.a),
        }
    }

    pub fn relative_luminance(self) -> f64 {
        let l = |c: u8| srgb_to_linear_f64(c as f64 / 255.0);
        0.2126 * l(self.r) + 0.7152 * l(self.g) + 0.0722 * l(self.b)
    }
}

pub fn srgb_to_linear_f64(c: f64) -> f64 {
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

pub fn contrast_ratio(a: Rgba, b: Rgba) -> f64 {
    let (la, lb) = (a.relative_luminance(), b.relative_luminance());
    (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
}

/// The 7th palette: black, white and blue (in-game overlay v2). Values are sRGB.
pub mod vd {
    use super::Rgba;

    /// Panel glass tint (alpha as the caller sets it).
    pub const SURFACE_0: Rgba = Rgba::hex(0x080A0E);
    /// Cards, rows at rest.
    pub const SURFACE_1: Rgba = Rgba::hex(0x0E1118);
    /// Row hover / focused background.
    pub const SURFACE_2: Rgba = Rgba::hex(0x161A23);
    /// Stepper and slider track.
    pub const SURFACE_3: Rgba = Rgba::hex(0x1E2430);
    /// Hairlines: white at 10 %.
    pub const EDGE: Rgba = Rgba {
        r: 255,
        g: 255,
        b: 255,
        a: 26,
    };
    pub const TEXT: Rgba = Rgba::hex(0xF2F4F8);
    pub const TEXT_DIM: Rgba = Rgba::hex(0x9AA3B2);
    pub const TEXT_FAINT: Rgba = Rgba::hex(0x5F6878);
    /// Focus, toggles on, active tab, knob.
    pub const ACCENT: Rgba = Rgba::hex(0x3D8BFF);
    /// Accent at rest (tab underline off state).
    pub const ACCENT_DIM: Rgba = Rgba::hex(0x1E4C8F);
    pub const OK: Rgba = Rgba::hex(0x60CD82);
    /// Restart banner, conflicts.
    pub const WARN: Rgba = Rgba::hex(0xF0BE50);
    /// Errors, "unbound".
    pub const BAD: Rgba = Rgba::hex(0xF05F5F);
    /// HUD VRAM bar.
    pub const VRAM: Rgba = Rgba::hex(0x5AAAFF);

    // Token names the code depends on, mapped onto the palette above.
    pub const SURFACE_VOID: Rgba = SURFACE_0;
    pub const SURFACE_BASE: Rgba = SURFACE_1;
    pub const SURFACE_RAISED: Rgba = SURFACE_2;
    pub const SURFACE_OVERLAY: Rgba = SURFACE_3;
    pub const SURFACE_HOVER: Rgba = SURFACE_2;

    pub const TEXT_PRIMARY: Rgba = TEXT;
    pub const TEXT_SECONDARY: Rgba = TEXT_DIM;
    /// Third rank of text that still has to read (AA): a mid grey, not the disabled tone.
    pub const TEXT_TERTIARY: Rgba = Rgba::hex(0x8C95A5);
    pub const TEXT_DISABLED: Rgba = TEXT_FAINT;

    pub const BORDER_HAIRLINE: Rgba = EDGE;
    pub const BORDER_STRONG: Rgba = Rgba {
        r: 255,
        g: 255,
        b: 255,
        a: 46,
    };
    pub const BORDER_CONTROL: Rgba = Rgba {
        r: 255,
        g: 255,
        b: 255,
        a: 72,
    };
    pub const BORDER_CONTROL_GLASS: Rgba = Rgba {
        r: 255,
        g: 255,
        b: 255,
        a: 92,
    };

    pub const FOCUS_RING: Rgba = Rgba::hex(0x7FB4FF);

    pub const ACCENT_SUNSET: Rgba = FOCUS_RING;
    pub const ACCENT_CORAL: Rgba = BAD;
    pub const ACCENT_MAGENTA: Rgba = ACCENT;
    pub const ACCENT_CYAN: Rgba = ACCENT;
    /// Text on an accent fill.
    pub const ON_ACCENT: Rgba = SURFACE_0;

    /// The accent sweep: accent, accent, focus ring; every stop keeps `ON_ACCENT` text at AA.
    pub const SUNSET_STOPS: [Rgba; 3] = [ACCENT, ACCENT, FOCUS_RING];
    pub const SUNSET_ANGLE_DEG: f32 = 135.0;

    pub const STATUS_SUCCESS: Rgba = OK;
    pub const STATUS_INFO: Rgba = VRAM;
    pub const STATUS_WARNING: Rgba = WARN;
    pub const STATUS_DANGER: Rgba = BAD;
    pub const STATUS_DANGER_TEXT: Rgba = Rgba::hex(0xF57A7A);
    pub const STATUS_EXPERIMENTAL: Rgba = Rgba::hex(0x9FB4FF);

    pub const GLASS_DIM: f32 = 0.35;
    pub const GLASS_TINT_SHEET: Rgba = SURFACE_0.with_alpha(219);
    pub const GLASS_TINT_FULL: Rgba = SURFACE_1.with_alpha(219);
    pub const GLASS_TINT_ALPHA: f32 = 0.86;
    pub const GLASS_EDGE: Rgba = Rgba {
        r: 255,
        g: 255,
        b: 255,
        a: 20,
    };
    /// The sheet tint at 86 % over a white scene.
    pub const GLASS_WORST_CASE: Rgba = Rgba::hex(0x2A2C30);
    pub const SHEEN_MIN: f32 = 0.04;
    pub const SHEEN_MAX: f32 = 0.10;
    pub const FOCUS_FILL: Rgba = ACCENT.with_alpha(26);
    pub const FOCUS_GLOW: Rgba = ACCENT.with_alpha(89);
    pub const PLAY_GLOW: Rgba = ACCENT.with_alpha(89);

    /// Keycap.
    pub const RADIUS_XS: f32 = 6.0;
    /// Row.
    pub const RADIUS_S: f32 = 8.0;
    /// Card.
    pub const RADIUS_M: f32 = 10.0;
    /// Panel.
    pub const RADIUS_L: f32 = 14.0;
    pub const RADIUS_PILL: f32 = 999.0;
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SpringToken {
    pub name: &'static str,
    pub k: f64,
    pub zeta: f64,
}

pub const SPRING_FOCUS: SpringToken = SpringToken {
    name: "vd.spring.focus",
    k: 1400.0,
    zeta: 1.0,
};
pub const SPRING_SNAP: SpringToken = SpringToken {
    name: "vd.spring.snap",
    k: 900.0,
    zeta: 0.82,
};
pub const SPRING_TOGGLE: SpringToken = SpringToken {
    name: "vd.spring.toggle",
    k: 1000.0,
    zeta: 0.70,
};
pub const SPRING_SHEET: SpringToken = SpringToken {
    name: "vd.spring.sheet",
    k: 380.0,
    zeta: 0.90,
};
pub const SPRING_TOAST: SpringToken = SpringToken {
    name: "vd.spring.toast",
    k: 520.0,
    zeta: 0.72,
};
pub const SPRING_PAGE: SpringToken = SpringToken {
    name: "vd.spring.page",
    k: 260.0,
    zeta: 1.0,
};
pub const SPRING_GENTLE: SpringToken = SpringToken {
    name: "vd.spring.gentle",
    k: 170.0,
    zeta: 1.0,
};

pub const SPRINGS: [SpringToken; 7] = [
    SPRING_FOCUS,
    SPRING_SNAP,
    SPRING_TOGGLE,
    SPRING_SHEET,
    SPRING_TOAST,
    SPRING_PAGE,
    SPRING_GENTLE,
];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TypeToken {
    pub size: f32,
    pub line: f32,
    pub semibold: bool,
}

/// The 7th type scale: 40 title, 24 section, 20 row label, 17 body, 15 hint, 13 caption, 12 keycap.
pub mod ty {
    use super::TypeToken;

    pub const DISPLAY: TypeToken = TypeToken {
        size: 48.0,
        line: 52.0,
        semibold: true,
    };
    /// Title: the tab's name in the panel header.
    pub const TITLE: TypeToken = TypeToken {
        size: 40.0,
        line: 46.0,
        semibold: true,
    };
    /// Section: group headers.
    pub const SECTION: TypeToken = TypeToken {
        size: 24.0,
        line: 30.0,
        semibold: true,
    };
    /// Row label.
    pub const ROW: TypeToken = TypeToken {
        size: 20.0,
        line: 26.0,
        semibold: true,
    };
    pub const BODY: TypeToken = TypeToken {
        size: 17.0,
        line: 24.0,
        semibold: false,
    };
    /// Hint: blurbs and secondary lines.
    pub const HINT: TypeToken = TypeToken {
        size: 15.0,
        line: 20.0,
        semibold: false,
    };
    /// Caption: badges, pills, the HUD's small print.
    pub const CAPTION: TypeToken = TypeToken {
        size: 13.0,
        line: 16.0,
        semibold: true,
    };
    /// Keycap text.
    pub const KEYCAP: TypeToken = TypeToken {
        size: 12.0,
        line: 14.0,
        semibold: true,
    };

    // Names the code depends on, mapped onto the scale above.
    pub const TITLE_L: TypeToken = TITLE;
    pub const TITLE_M: TypeToken = SECTION;
    pub const LABEL: TypeToken = TypeToken {
        size: 17.0,
        line: 24.0,
        semibold: true,
    };
    pub const OVERLINE: TypeToken = CAPTION;

    pub const TV_DISPLAY: TypeToken = TypeToken {
        size: 72.0,
        line: 76.0,
        semibold: true,
    };
    pub const TV_TITLE_L: TypeToken = TypeToken {
        size: 44.0,
        line: 50.0,
        semibold: true,
    };
    pub const TV_TITLE_M: TypeToken = TypeToken {
        size: 34.0,
        line: 40.0,
        semibold: true,
    };
    pub const TV_LABEL: TypeToken = TypeToken {
        size: 30.0,
        line: 36.0,
        semibold: true,
    };
    pub const TV_BODY: TypeToken = TypeToken {
        size: 28.0,
        line: 36.0,
        semibold: false,
    };
    pub const TV_CAPTION: TypeToken = TypeToken {
        size: 28.0,
        line: 34.0,
        semibold: false,
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ingame_ui_v2_hex_values_are_exact() {
        assert_eq!(vd::SURFACE_0, Rgba::hex(0x080A0E));
        assert_eq!(vd::SURFACE_1, Rgba::hex(0x0E1118));
        assert_eq!(vd::SURFACE_2, Rgba::hex(0x161A23));
        assert_eq!(vd::SURFACE_3, Rgba::hex(0x1E2430));
        assert_eq!(
            vd::EDGE,
            Rgba {
                r: 255,
                g: 255,
                b: 255,
                a: 26
            }
        );
        assert_eq!(vd::TEXT, Rgba::hex(0xF2F4F8));
        assert_eq!(vd::TEXT_DIM, Rgba::hex(0x9AA3B2));
        assert_eq!(vd::TEXT_FAINT, Rgba::hex(0x5F6878));
        assert_eq!(vd::ACCENT, Rgba::hex(0x3D8BFF));
        assert_eq!(vd::ACCENT_DIM, Rgba::hex(0x1E4C8F));
        assert_eq!(vd::FOCUS_RING, Rgba::hex(0x7FB4FF));
        assert_eq!(
            [vd::OK, vd::WARN, vd::BAD, vd::VRAM],
            [
                Rgba::hex(0x60CD82),
                Rgba::hex(0xF0BE50),
                Rgba::hex(0xF05F5F),
                Rgba::hex(0x5AAAFF)
            ]
        );
        // The names the code depends on follow the palette.
        assert_eq!(vd::SURFACE_VOID, vd::SURFACE_0);
        assert_eq!(vd::SURFACE_BASE, vd::SURFACE_1);
        assert_eq!(vd::SURFACE_HOVER, vd::SURFACE_2);
        assert_eq!(vd::SURFACE_OVERLAY, vd::SURFACE_3);
        assert_eq!(vd::TEXT_PRIMARY, vd::TEXT);
        assert_eq!(vd::TEXT_SECONDARY, vd::TEXT_DIM);
        assert_eq!(vd::TEXT_DISABLED, vd::TEXT_FAINT);
        assert_eq!(vd::BORDER_HAIRLINE, vd::EDGE);
        assert_eq!(vd::ACCENT_CYAN, vd::ACCENT);
        assert_eq!(vd::SUNSET_STOPS, [vd::ACCENT, vd::ACCENT, vd::FOCUS_RING]);
        assert_eq!(vd::ON_ACCENT, vd::SURFACE_0);
        assert_eq!(
            [
                vd::STATUS_SUCCESS,
                vd::STATUS_INFO,
                vd::STATUS_WARNING,
                vd::STATUS_DANGER
            ],
            [vd::OK, vd::VRAM, vd::WARN, vd::BAD]
        );
        assert_eq!(
            [vd::RADIUS_XS, vd::RADIUS_S, vd::RADIUS_M, vd::RADIUS_L],
            [6.0, 8.0, 10.0, 14.0]
        );
    }

    #[test]
    fn ingame_ui_v2_type_scale_is_exact() {
        let sizes = [
            ty::TITLE,
            ty::SECTION,
            ty::ROW,
            ty::BODY,
            ty::HINT,
            ty::CAPTION,
            ty::KEYCAP,
        ]
        .map(|t| t.size);
        assert_eq!(sizes, [40.0, 24.0, 20.0, 17.0, 15.0, 13.0, 12.0]);
        assert_eq!(ty::TITLE_L, ty::TITLE);
        assert_eq!(ty::TITLE_M, ty::SECTION);
        assert_eq!(ty::OVERLINE, ty::CAPTION);
    }

    #[test]
    fn glass_tint_alpha_is_086() {
        assert_eq!(
            (vd::GLASS_TINT_ALPHA * 255.0).round() as u8,
            vd::GLASS_TINT_SHEET.a
        );
    }

    #[test]
    fn spring_tokens_match_report_05() {
        let table: Vec<(f64, f64)> = SPRINGS.iter().map(|s| (s.k, s.zeta)).collect();
        assert_eq!(
            table,
            vec![
                (1400.0, 1.0),
                (900.0, 0.82),
                (1000.0, 0.70),
                (380.0, 0.90),
                (520.0, 0.72),
                (260.0, 1.0),
                (170.0, 1.0)
            ]
        );
    }

    #[test]
    fn ingame_ui_v2_contrast_claims_hold() {
        for surface in [
            vd::SURFACE_0,
            vd::SURFACE_1,
            vd::SURFACE_2,
            vd::SURFACE_3,
            vd::GLASS_WORST_CASE,
        ] {
            assert!(contrast_ratio(vd::TEXT, surface) >= 12.5, "{surface:?}");
            assert!(contrast_ratio(vd::TEXT_DIM, surface) >= 5.4, "{surface:?}");
            assert!(
                contrast_ratio(vd::TEXT_TERTIARY, surface) >= 4.5,
                "{surface:?}"
            );
            assert!(
                contrast_ratio(vd::FOCUS_RING, surface) >= 6.5,
                "{surface:?}"
            );
            for status in [
                vd::OK,
                vd::WARN,
                vd::VRAM,
                vd::STATUS_DANGER_TEXT,
                vd::STATUS_EXPERIMENTAL,
            ] {
                assert!(
                    contrast_ratio(status, surface) >= 5.0,
                    "{status:?} on {surface:?}"
                );
            }
        }
        // The accent and the error red are fills first; as text they read on every panel surface.
        for surface in [vd::SURFACE_0, vd::SURFACE_1, vd::SURFACE_2, vd::SURFACE_3] {
            assert!(contrast_ratio(vd::ACCENT, surface) >= 4.5, "{surface:?}");
            assert!(contrast_ratio(vd::BAD, surface) >= 4.5, "{surface:?}");
        }
        // Disabled text is the one rank that is allowed under AA; it still reads at 3:1 on the panel.
        assert!(contrast_ratio(vd::TEXT_FAINT, vd::SURFACE_1) >= 3.0);
        assert!(contrast_ratio(vd::ON_ACCENT, vd::ACCENT) > 5.5);
        assert!(contrast_ratio(vd::ON_ACCENT, vd::FOCUS_RING) > 8.0);
    }

    #[test]
    fn pack_round_trips() {
        let c = Rgba {
            r: 1,
            g: 2,
            b: 3,
            a: 4,
        };
        assert_eq!(Rgba::unpack(c.pack()), c);
        assert_eq!(c.pack(), 0x04030201);
    }
}
