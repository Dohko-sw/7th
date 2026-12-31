use larp_settings_core::pipeline::FgBackend;

// larp-game owns the option definitions. Compile its data here without adding a
// package dependency, so both settings surfaces use the same choices and timing.
#[allow(dead_code)]
#[path = "../../larp-game/src/settings.rs"]
mod game_settings;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum When {
    Now,
    Reset,
    Start,
}

/// The categories of the F10 panel, in the order of its side rail.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Tab {
    Image,
    Fluidity,
    Effects,
    Screen,
    Controls,
    General,
    Achievements,
}

impl Tab {
    pub const ALL: [Tab; 7] = [
        Tab::Image,
        Tab::Fluidity,
        Tab::Effects,
        Tab::Screen,
        Tab::Controls,
        Tab::General,
        Tab::Achievements,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Tab::Image => "Image",
            Tab::Fluidity => "Fluidité",
            Tab::Effects => "Effets",
            Tab::Screen => "Écran",
            Tab::Controls => "Commandes",
            Tab::General => "Général",
            Tab::Achievements => "Succès",
        }
    }

    /// The sentence under the category's title.
    pub fn about(self) -> &'static str {
        match self {
            Tab::Image => "La qualité et la netteté de l'image.",
            Tab::Fluidity => "Le nombre d'images par seconde et la réactivité.",
            Tab::Effects => "Les effets ajoutés à l'image.",
            Tab::Screen => "La fenêtre, la résolution et le HDR.",
            Tab::Controls => "Le clavier, la souris et la manette.",
            Tab::General => "Le compteur de FPS, le menu et le jeu.",
            Tab::Achievements => "Les succès que tu as débloqués.",
        }
    }

    /// The categories listed, Achievements (the last) only while they are on.
    pub(crate) fn shown(achievements_enabled: bool) -> &'static [Tab] {
        if achievements_enabled { &Tab::ALL } else { &Tab::ALL[..Tab::ALL.len() - 1] }
    }

    pub fn index(self) -> usize {
        self as usize
    }

    pub fn step(self, delta: i32) -> Tab {
        let n = Tab::ALL.len() as i32;
        Tab::ALL[(self.index() as i32 + delta).rem_euclid(n) as usize]
    }
}

/// A row of the panel: its category, its setting and the line of help under its title.
pub struct PanelRow {
    pub tab: Tab,
    pub id: SettingId,
    pub help: &'static str,
}

const fn row(tab: Tab, id: SettingId, help: &'static str) -> PanelRow {
    PanelRow { tab, id, help }
}

/// Everything the panel lists, in display order. The other settings are the launcher's.
pub const PANEL: &[PanelRow] = &[
    row(Tab::Image, SettingId::GraphicsPreset, "Règle toute l'image d'un coup."),
    row(Tab::Image, SettingId::Upscaler, "Gagne des FPS. DLSS pour NVIDIA."),
    row(Tab::Image, SettingId::UpscaleQuality, "Performance donne plus de FPS."),
    row(Tab::Image, SettingId::RayReconstruction, "Nettoie la lumière et les reflets. NVIDIA RTX."),
    row(Tab::Image, SettingId::RtQuality, "La finesse des lumières et des reflets."),
    row(Tab::Image, SettingId::TextureDetail, "À baisser si la carte manque de mémoire."),
    row(Tab::Image, SettingId::Sharpening, "Rend l'image plus nette."),
    row(Tab::Fluidity, SettingId::FrameGen, "Ajoute des images entre les vraies."),
    row(Tab::Fluidity, SettingId::Refresh, "Illimité donne le plus de FPS."),
    row(Tab::Fluidity, SettingId::Vsync, "Évite les coupures horizontales à l'image."),
    row(Tab::Fluidity, SettingId::Reflex, "Le jeu répond plus vite."),
    row(Tab::Effects, SettingId::MotionBlur, "Floute les mouvements rapides."),
    row(Tab::Effects, SettingId::DepthOfField, "Floute ce qui est loin du regard."),
    row(Tab::Effects, SettingId::Vignette, "Assombrit les bords de l'écran."),
    row(Tab::Effects, SettingId::HeatHaze, "L'air qui ondule quand il fait chaud."),
    row(Tab::Effects, SettingId::TextureBias, "À monter si la pluie brille en blanc."),
    row(Tab::Screen, SettingId::WindowMode, "La façon dont le jeu remplit l'écran."),
    row(Tab::Screen, SettingId::Resolution, "La taille de l'image du jeu."),
    row(Tab::Screen, SettingId::Hdr, "Seulement si ton écran est HDR."),
    row(Tab::Screen, SettingId::HdrPeak, "Le maximum que ton écran peut afficher."),
    row(Tab::Screen, SettingId::HdrPaperWhite, "À baisser si l'image est trop claire."),
    row(Tab::Controls, SettingId::OpenBindings, "Tes touches et la vitesse de la souris."),
    row(Tab::Controls, SettingId::InvertY, "Pousser la souris fait regarder vers le bas."),
    row(Tab::Controls, SettingId::FirstPerson, "La touche F7 la change aussi."),
    row(Tab::Controls, SettingId::KeyboardDriving, "Avancer, freiner et frein à main au clavier."),
    row(Tab::Controls, SettingId::DsHaptics, "Les vibrations fines de la DualSense."),
    row(Tab::Controls, SettingId::DsTriggers, "La résistance des gâchettes de la DualSense."),
    row(Tab::General, SettingId::PerfHud, "La touche F9 le change aussi."),
    row(Tab::General, SettingId::PerfCorner, "Le coin de l'écran où il s'affiche."),
    row(Tab::General, SettingId::PadChord, "Start et Select ensemble ouvrent ce menu."),
];

#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SettingId {
    Upscaler,
    UpscaleQuality,
    DlssPreset,
    RayReconstruction,
    RtQuality,
    PathTracing,
    StandaloneRtao,
    RtDistantFull,
    RrPreset,
    RrMode,
    FrameGen,
    StreamlineFg,
    FgCamera,
    Reflex,
    Refresh,
    Hdr,
    Exposure,
    HdrPeak,
    Sharpening,
    TextureDetail,
    MotionBlur,
    HudPlacement,
    HudScale,
    Language,
    PerfHud,
    OpenBindings,
    Prompts,
    ReduceMotion,
    BootHint,
    PadChord,
    FrameWarp,
    DlssNr,
    HdrPaperWhite,
    KbmEnabled,
    KeyboardDriving,
    HeatHaze,
    DepthOfField,
    Vignette,
    Resolution,
    Vsync,
    VramLimit,
    NvapiCvv,
    RtGiUltra,
    ControlPreset,
    FirstPerson,
    TouchpadMap,
    PadFirstPerson,
    WindowMode,
    HdrBrightness,
    SharpenMode,
    DsTriggers,
    DsHaptics,
    DsPs5Feel,
    Achievements,
    AimVignette,
    PerfOverlayStyle,
    OverlayStyle,
    PerfCorner,
    ShaderToast,
    WeatherFix,
    RainFix,
    FirstPersonFov,
    LookSensitivity,
    InvertY,
    WheelInvert,
    VehicleAutoCenter,
    MixedInput,
    TextureBias,
    ViewDistance,
    SoftShadows,
    LodScale,
    Aniso16,
    HairTileShadows,
    TreeTessellation,
    DirectionalShadowQuality,
    SunShadowSharpness,
    LocalShadowQuality,
    VolumetricsQuality,
    ReflectionQuality,
    WaterQuality,
    CardBudget,
    ScalingMode,
    Taa,
    Gamma,
    StreamBudget,
    MotionBlurLimit,
    FramePacing,
    NoTearing,
    SyncInterval,
    BackgroundFps,
    HdrAuto,
    HdrTonemap,
    DsHapticsGain,
    DsTriggerStrength,
    DsTriggerRumble,
    DsSpeaker,
    DsSpeakerGain,
    DsPoliceRadio,
    DsLightbar,
    HudSpecs,
    DlssNrIntensity,
    DlssNrStructure,
    DlssNrTone,
    DlssNrSkin,
    DlssNrBuild,
    FrameWarpWithFg,
    MfgUnlocker,
    WaterDisturberOrder,
    LegacyAudioClamp,
    GraphicsPreset,
    RawTweaks,
    RawAmbientLightingQuality,
    RawDesiredFps,
    RawGlobalIlluminationQuality,
    RawGraphicsQualityPreset,
    RawLightingQuality,
    RawMirrorQuality,
    RawParticleQuality,
    RawSubsurfaceScatterQuality,
    RawTessellation,
    RawTextureQuality,
    RawAsyncComputeEnabled,
    RawAlphaTransmission,
    RawBvhQuality,
    RawDamageModelsEnabled,
    RawDecalQuality,
    RawDecorationResolutionShift,
    RawDeepsurfaceQuality,
    RawDirectionalScreenSpaceShadowQuality,
    RawFurDisplayQuality,
    RawGrassLod,
    RawHairGpuMemoryBudget,
    RawHairSimulationQuality,
    RawTexLodScaleGlobal,
    RawTexLodScaleMatHigh,
    RawTexLodScaleMatMed,
    RawTexLodScaleMatLow,
    RawTexLodScaleBuildings,
    RawTexLodScaleObjects,
    RawTexLodScaleHd,
    RawTexLodScaleOrphanHd,
    RawTexLodScaleLod,
    RawTexLodScaleSlod1,
    RawTexLodScaleSlod2,
    RawTexLodScaleSlod3,
    RawTexLodScaleSlod4,
    RawSmallCullThreshold,
    RawMaxTexUpgradesPerFrame,
    RawTextureStreamingQuality,
    RawLensFlaresScreenResDivExponent,
    RawParticleLightingQuality,
    RawPedMaxTextureQuality,
    RawPedPropMaxTextureQuality,
    RawPomQuality,
    RawRtDirectionalShadows,
    RawRtLocalShadows,
    RawRtLodLightShadows,
    RawRtDynamicShadows,
    RawShadowAlphaShadowQuality,
    RawShadowAlphaTintedShadows,
    RawShadowGrassShadows,
    RawShadowLongShadows,
    RawShadowParticleShadows,
    RawSharpenIntensity,
    RawSsroSampleCount,
    RawTransferQueuesEnabled,
    RawTreeQuality,
    RawImposterQuality,
    RawVehicleLodBias,
    RawVehicleMaxTextureQuality,
    RawVehicleHdCount,
    RawVolumetricsLightingQuality,
    RawVolumetricsRaymarchQuality,
    RawVolumetricsRaymarchResolutionUnclamped,
    RawWaterLightingQuality,
    RawWaterReflectionResX,
    RawWaterReflectionResY,
    RawWaterReflectionSsr,
    RawWaterSimulationQuality,
    RawWaterSurfaceWaveSimQuality,
    RawWaterTessellationQuality,
    RawWeaponMaxTextureQuality,
    RawWorldHeightShadowQuality,
    RawMapMsaa,
    RawVrsEnabled,
    RawTimecycleQuality,
    RawManualMipBias,
    HdrExposure,
    HdrHighlights,
    HdrShadows,
    HdrContrast,
    HdrSaturation,
    HdrHighlightSaturation,
    HdrBlowout,
    HdrBlackFloor,
    HdrVignette,
    HdrDither,
    HdrHueCorrection,
    HdrGradeStrength,
    HdrWhiteClip,
    HdrGammaCorrection,
    HdrHueProcessor,
    HdrPerChannel,
    HdrBlowoutRestoration,
    HdrSaturationCorrection,
    HdrGradeHueCorrection,
    HdrRenodxUpgrade,
    MotionBlurScale,
}

pub const SETTING_COUNT: usize = 208;

impl SettingId {
    pub const ALL: [SettingId; SETTING_COUNT] = [
        SettingId::Upscaler,
        SettingId::UpscaleQuality,
        SettingId::DlssPreset,
        SettingId::RayReconstruction,
        SettingId::RtQuality,
        SettingId::PathTracing,
        SettingId::StandaloneRtao,
        SettingId::RtDistantFull,
        SettingId::RrPreset,
        SettingId::RrMode,
        SettingId::FrameGen,
        SettingId::StreamlineFg,
        SettingId::FgCamera,
        SettingId::Reflex,
        SettingId::Refresh,
        SettingId::Hdr,
        SettingId::Exposure,
        SettingId::HdrPeak,
        SettingId::Sharpening,
        SettingId::TextureDetail,
        SettingId::MotionBlur,
        SettingId::HudPlacement,
        SettingId::HudScale,
        SettingId::Language,
        SettingId::PerfHud,
        SettingId::OpenBindings,
        SettingId::Prompts,
        SettingId::ReduceMotion,
        SettingId::BootHint,
        SettingId::PadChord,
        SettingId::FrameWarp,
        SettingId::DlssNr,
        SettingId::HdrPaperWhite,
        SettingId::KbmEnabled,
        SettingId::KeyboardDriving,
        SettingId::HeatHaze,
        SettingId::DepthOfField,
        SettingId::Vignette,
        SettingId::Resolution,
        SettingId::Vsync,
        SettingId::VramLimit,
        SettingId::NvapiCvv,
        SettingId::RtGiUltra,
        SettingId::ControlPreset,
        SettingId::FirstPerson,
        SettingId::TouchpadMap,
        SettingId::PadFirstPerson,
        SettingId::WindowMode,
        SettingId::HdrBrightness,
        SettingId::SharpenMode,
        SettingId::DsTriggers,
        SettingId::DsHaptics,
        SettingId::DsPs5Feel,
        SettingId::Achievements,
        SettingId::AimVignette,
        SettingId::PerfOverlayStyle,
        SettingId::OverlayStyle,
        SettingId::PerfCorner,
        SettingId::ShaderToast,
        SettingId::WeatherFix,
        SettingId::RainFix,
        SettingId::FirstPersonFov,
        SettingId::LookSensitivity,
        SettingId::InvertY,
        SettingId::WheelInvert,
        SettingId::VehicleAutoCenter,
        SettingId::MixedInput,
        SettingId::TextureBias,
        SettingId::ViewDistance,
        SettingId::SoftShadows,
        SettingId::LodScale,
        SettingId::Aniso16,
        SettingId::HairTileShadows,
        SettingId::TreeTessellation,
        SettingId::DirectionalShadowQuality,
        SettingId::SunShadowSharpness,
        SettingId::LocalShadowQuality,
        SettingId::VolumetricsQuality,
        SettingId::ReflectionQuality,
        SettingId::WaterQuality,
        SettingId::CardBudget,
        SettingId::ScalingMode,
        SettingId::Taa,
        SettingId::Gamma,
        SettingId::StreamBudget,
        SettingId::MotionBlurLimit,
        SettingId::FramePacing,
        SettingId::NoTearing,
        SettingId::SyncInterval,
        SettingId::BackgroundFps,
        SettingId::HdrAuto,
        SettingId::HdrTonemap,
        SettingId::DsHapticsGain,
        SettingId::DsTriggerStrength,
        SettingId::DsTriggerRumble,
        SettingId::DsSpeaker,
        SettingId::DsSpeakerGain,
        SettingId::DsPoliceRadio,
        SettingId::DsLightbar,
        SettingId::HudSpecs,
        SettingId::DlssNrIntensity,
        SettingId::DlssNrStructure,
        SettingId::DlssNrTone,
        SettingId::DlssNrSkin,
        SettingId::DlssNrBuild,
        SettingId::FrameWarpWithFg,
        SettingId::MfgUnlocker,
        SettingId::WaterDisturberOrder,
        SettingId::LegacyAudioClamp,
        SettingId::GraphicsPreset,
        SettingId::RawTweaks,
        SettingId::RawAmbientLightingQuality,
        SettingId::RawDesiredFps,
        SettingId::RawGlobalIlluminationQuality,
        SettingId::RawGraphicsQualityPreset,
        SettingId::RawLightingQuality,
        SettingId::RawMirrorQuality,
        SettingId::RawParticleQuality,
        SettingId::RawSubsurfaceScatterQuality,
        SettingId::RawTessellation,
        SettingId::RawTextureQuality,
        SettingId::RawAsyncComputeEnabled,
        SettingId::RawAlphaTransmission,
        SettingId::RawBvhQuality,
        SettingId::RawDamageModelsEnabled,
        SettingId::RawDecalQuality,
        SettingId::RawDecorationResolutionShift,
        SettingId::RawDeepsurfaceQuality,
        SettingId::RawDirectionalScreenSpaceShadowQuality,
        SettingId::RawFurDisplayQuality,
        SettingId::RawGrassLod,
        SettingId::RawHairGpuMemoryBudget,
        SettingId::RawHairSimulationQuality,
        SettingId::RawTexLodScaleGlobal,
        SettingId::RawTexLodScaleMatHigh,
        SettingId::RawTexLodScaleMatMed,
        SettingId::RawTexLodScaleMatLow,
        SettingId::RawTexLodScaleBuildings,
        SettingId::RawTexLodScaleObjects,
        SettingId::RawTexLodScaleHd,
        SettingId::RawTexLodScaleOrphanHd,
        SettingId::RawTexLodScaleLod,
        SettingId::RawTexLodScaleSlod1,
        SettingId::RawTexLodScaleSlod2,
        SettingId::RawTexLodScaleSlod3,
        SettingId::RawTexLodScaleSlod4,
        SettingId::RawSmallCullThreshold,
        SettingId::RawMaxTexUpgradesPerFrame,
        SettingId::RawTextureStreamingQuality,
        SettingId::RawLensFlaresScreenResDivExponent,
        SettingId::RawParticleLightingQuality,
        SettingId::RawPedMaxTextureQuality,
        SettingId::RawPedPropMaxTextureQuality,
        SettingId::RawPomQuality,
        SettingId::RawRtDirectionalShadows,
        SettingId::RawRtLocalShadows,
        SettingId::RawRtLodLightShadows,
        SettingId::RawRtDynamicShadows,
        SettingId::RawShadowAlphaShadowQuality,
        SettingId::RawShadowAlphaTintedShadows,
        SettingId::RawShadowGrassShadows,
        SettingId::RawShadowLongShadows,
        SettingId::RawShadowParticleShadows,
        SettingId::RawSharpenIntensity,
        SettingId::RawSsroSampleCount,
        SettingId::RawTransferQueuesEnabled,
        SettingId::RawTreeQuality,
        SettingId::RawImposterQuality,
        SettingId::RawVehicleLodBias,
        SettingId::RawVehicleMaxTextureQuality,
        SettingId::RawVehicleHdCount,
        SettingId::RawVolumetricsLightingQuality,
        SettingId::RawVolumetricsRaymarchQuality,
        SettingId::RawVolumetricsRaymarchResolutionUnclamped,
        SettingId::RawWaterLightingQuality,
        SettingId::RawWaterReflectionResX,
        SettingId::RawWaterReflectionResY,
        SettingId::RawWaterReflectionSsr,
        SettingId::RawWaterSimulationQuality,
        SettingId::RawWaterSurfaceWaveSimQuality,
        SettingId::RawWaterTessellationQuality,
        SettingId::RawWeaponMaxTextureQuality,
        SettingId::RawWorldHeightShadowQuality,
        SettingId::RawMapMsaa,
        SettingId::RawVrsEnabled,
        SettingId::RawTimecycleQuality,
        SettingId::RawManualMipBias,
        SettingId::HdrExposure,
        SettingId::HdrHighlights,
        SettingId::HdrShadows,
        SettingId::HdrContrast,
        SettingId::HdrSaturation,
        SettingId::HdrHighlightSaturation,
        SettingId::HdrBlowout,
        SettingId::HdrBlackFloor,
        SettingId::HdrVignette,
        SettingId::HdrDither,
        SettingId::HdrHueCorrection,
        SettingId::HdrGradeStrength,
        SettingId::HdrWhiteClip,
        SettingId::HdrGammaCorrection,
        SettingId::HdrHueProcessor,
        SettingId::HdrPerChannel,
        SettingId::HdrBlowoutRestoration,
        SettingId::HdrSaturationCorrection,
        SettingId::HdrGradeHueCorrection,
        SettingId::HdrRenodxUpgrade,
        SettingId::MotionBlurScale,
    ];

    pub const fn index(self) -> usize {
        self as usize
    }

    pub const fn spec(self) -> &'static SettingSpec {
        &CATALOG[self.index()]
    }

    /// The `lmb.toml` key this row saves and the token each of its options writes there.
    pub const fn canon(self) -> Option<&'static Canon> {
        crate::canon::of(self)
    }

    pub const fn game_key(self) -> Option<&'static str> {
        match self {
            Self::RrPreset => Some("rr_preset"),
            Self::Exposure => Some("exposure"),
            Self::HudPlacement => Some("hud_placement"),
            Self::HudScale => Some("hud_scale"),
            Self::VramLimit => Some("vram_limit"),
            Self::NvapiCvv => Some("nvapi_cvv"),
            Self::Language => Some("language"),
            Self::HdrExposure => Some("hdr_exposure"),
            Self::HdrHighlights => Some("hdr_highlights"),
            Self::HdrShadows => Some("hdr_shadows"),
            Self::HdrContrast => Some("hdr_contrast"),
            Self::HdrSaturation => Some("hdr_saturation"),
            Self::HdrHighlightSaturation => Some("hdr_highlight_saturation"),
            Self::HdrBlowout => Some("hdr_blowout"),
            Self::HdrBlackFloor => Some("hdr_black_floor"),
            Self::HdrVignette => Some("hdr_vignette"),
            Self::HdrDither => Some("hdr_dither"),
            Self::HdrHueCorrection => Some("hdr_hue_correction"),
            Self::HdrGradeStrength => Some("hdr_grade_strength"),
            Self::HdrWhiteClip => Some("hdr_white_clip"),
            Self::HdrGammaCorrection => Some("hdr_gamma_correction"),
            Self::HdrHueProcessor => Some("hdr_hue_processor"),
            Self::HdrPerChannel => Some("hdr_per_channel"),
            Self::HdrBlowoutRestoration => Some("hdr_blowout_restoration"),
            Self::HdrSaturationCorrection => Some("hdr_saturation_correction"),
            Self::HdrGradeHueCorrection => Some("hdr_grade_hue_correction"),
            Self::HdrRenodxUpgrade => Some("hdr_renodx_upgrade"),
            _ => None,
        }
    }

    /// The panel's row for this setting; none for the settings only the launcher shows.
    pub fn panel_row(self) -> Option<&'static PanelRow> {
        PANEL.iter().find(|r| r.id == self)
    }

    /// True for a field of the game's settings block (`raw_block`).
    pub fn is_raw(self) -> bool {
        self.canon().is_some_and(|canon| canon.section == "raw_block")
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Control {
    Toggle,
    Choice,
    Slider,
    /// A row that opens something on Enter or click instead of holding a value.
    Button,
}

/// Where a row lives in `lmb.toml` and the token each option index stands for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Canon {
    pub section: &'static str,
    pub key: &'static str,
    pub tokens: &'static [&'static str],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SettingSpec {
    pub id: SettingId,
    pub label: &'static str,
    pub when: When,
    pub control: Control,
    pub options: &'static [&'static str],
    pub default: u16,
}

pub mod value {
    pub const PRESET_FIRST_SAVED: u16 = 6;
    pub const OFF: u16 = 0;
    pub const ON: u16 = 1;
    pub const UPSCALER_DLSS: u16 = 0;
    pub const UPSCALER_OFF: u16 = 3;
    pub const UPSCALER_DLSS_RR: u16 = 4;
    pub const FG_OFF: u16 = 0;
    pub const FG_2X: u16 = 1;
    pub const FG_3X: u16 = 2;
    pub const FG_4X: u16 = 3;
    pub const FG_6X: u16 = 5;
    pub const FG_BACKEND_AUTO: u16 = 0;
    pub const FG_BACKEND_OFF: u16 = 1;
    pub const FG_BACKEND_STREAMLINE: u16 = 2;
    pub const FG_CAMERA_PROJECTION: u16 = 0;
    pub const FG_CAMERA_REAL: u16 = 1;
    pub const RT_STOCK: u16 = 0;
    pub const RT_CRISP: u16 = 1;
    pub const RT_MAX: u16 = 2;
    pub const RT_AUTO: u16 = 3;
    pub const PT_OFF: u16 = 0;
    pub const PT_LITE: u16 = 1;
    pub const PT_FULL: u16 = 2;
    pub const FPS_UNLIMITED: u16 = 0;
    pub const FPS_30: u16 = 1;
    pub const FPS_40: u16 = 2;
    pub const FPS_60: u16 = 3;
    pub const FPS_120: u16 = 4;
    pub const FPS_240: u16 = 5;
    pub const HUD_OFF: u16 = 0;
    pub const HUD_COMPACT: u16 = 1;
    pub const HUD_EXPANDED: u16 = 2;
    pub const PERF_STYLE_MODERN: u16 = 0;
    pub const PERF_STYLE_CLASSIC: u16 = 1;
    pub const OVERLAY_STYLE_MODERN: u16 = 0;
    pub const OVERLAY_STYLE_CLASSIC: u16 = 1;
    pub const CORNER_TOP_RIGHT: u16 = 0;
    pub const CORNER_TOP_CENTER: u16 = 1;
    pub const CORNER_TOP_LEFT: u16 = 2;
    pub const CORNER_BOTTOM_RIGHT: u16 = 3;
    pub const CORNER_BOTTOM_LEFT: u16 = 4;
    pub const PROMPTS_AUTO: u16 = 0;
    pub const PROMPTS_XBOX: u16 = 1;
    pub const PROMPTS_PLAYSTATION: u16 = 2;
    pub const PROMPTS_KEYBOARD: u16 = 3;
    pub const PROMPTS_STEAM: u16 = 4;
    pub const WINDOW_BORDERLESS: u16 = 0;
    pub const WINDOW_FULLSCREEN: u16 = 1;
    pub const WINDOW_WINDOWED: u16 = 2;
    pub const SHARPEN_NIS: u16 = 0;
    pub const SHARPEN_CAS: u16 = 1;
    pub const PAD_FIRST_PERSON_OFF: u16 = 0;
    pub const PAD_FIRST_PERSON_SQUARE_DPAD_DOWN: u16 = 1;
    pub const PAD_FIRST_PERSON_STICKS: u16 = 2;
    pub const PAD_FIRST_PERSON_GRIP: u16 = 3;
    pub const HDR_BRIGHTNESS_NEUTRAL: u16 = 10;
}

const OFF_ON: &[&str] = &["Désactivé", "Activé"];
/// The Controls row that opens the key-binding panel.
pub const OPEN_BINDINGS_LABEL: &str = "Touches clavier et souris";
pub const PRESET_CHOICES: &[&str] = &["Personnalisé", "PS5 Pro", "Series X", "Series S", "PC modeste 8 Go", "PC haut de gamme", "Sauvegarde 1", "Sauvegarde 2", "Sauvegarde 3", "Sauvegarde 4"];
pub const CUSTOM: &str = "Personnalisé";
/// The text of a row whose value is the engine's own default.
pub const DEFAULT_LABEL: &str = "Par défaut";

const fn same_key(a: &str, b: &str) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut i = 0;
    while i < a.len() {
        if a.as_bytes()[i] != b.as_bytes()[i] {
            return false;
        }
        i += 1;
    }
    true
}

const fn game_def(id: SettingId) -> &'static game_settings::Setting {
    let key = id.game_key().expect("game setting key");
    let mut i = 0;
    while i < game_settings::SETTINGS.len() {
        let def = &game_settings::SETTINGS[i];
        if same_key(def.key, key) {
            return def;
        }
        i += 1;
    }
    panic!("game setting definition missing")
}

/// The French text shown for one of the game's own option tokens. Numbers
/// and proper nouns pass through; the host matches these rows by index, so
/// the shown text never has to equal the token.
const fn french_choice(text: &'static str) -> &'static str {
    if same_key(text, "off") {
        "Désactivé"
    } else if same_key(text, "on") {
        "Activé"
    } else if same_key(text, "low") {
        "Bas"
    } else if same_key(text, "medium") {
        "Moyen"
    } else if same_key(text, "high") {
        "Élevé"
    } else if same_key(text, "ultra") {
        "Ultra"
    } else if same_key(text, "ultra+") {
        "Ultra+"
    } else if same_key(text, "auto") {
        "Auto"
    } else {
        text
    }
}

const fn game_choices<const N: usize>(id: SettingId) -> [&'static str; N] {
    let choices = game_def(id).choices;
    // The leading empty pick uses the engine's unset/default behavior.
    let mut labels = [""; N];
    let mut i = 0;
    while i < choices.len() {
        labels[i + 1] = french_choice(choices[i].text);
        i += 1;
    }
    labels
}

macro_rules! game_row {
    ($id:ident, $control:ident, $label:literal) => {
        SettingSpec {
            id: SettingId::$id,
            label: $label,
            when: match game_def(SettingId::$id).when {
                game_settings::When::Now => When::Now,
                game_settings::When::Reset => When::Reset,
                game_settings::When::Start(_) => When::Start,
            },
            control: Control::$control,
            options: &game_choices::<{ game_def(SettingId::$id).choices.len() + 1 }>(
                SettingId::$id,
            ),
            default: 0,
        }
    };
}

pub const CATALOG: [SettingSpec; SETTING_COUNT] = [
    SettingSpec {
        id: SettingId::Upscaler,
        label: "Upscaler",
        when: When::Reset,
        control: Control::Choice,
        options: &["DLSS", "FSR", "XeSS", "Désactivé", "DLSS RR", "DittoSR"],
        default: 0,
    },
    SettingSpec {
        id: SettingId::UpscaleQuality,
        label: "Qualité d'upscaling",
        when: When::Reset,
        control: Control::Choice,
        options: &["Performance", "Équilibré", "Qualité", "Ultra qualité", "DLAA", "Ultra performance"],
        default: 2,
    },
    SettingSpec {
        id: SettingId::DlssPreset,
        label: "Préréglage DLSS",
        when: When::Reset,
        control: Control::Choice,
        options: &["Auto", "Préréglage J", "Préréglage K", "Préréglage L", "Préréglage M"],
        default: 0,
    },
    SettingSpec {
        id: SettingId::RayReconstruction,
        label: "Ray Reconstruction",
        when: When::Reset,
        control: Control::Toggle,
        options: OFF_ON,
        default: 0,
    },
    SettingSpec {
        id: SettingId::RtQuality,
        label: "Qualité du ray tracing",
        when: When::Reset,
        control: Control::Choice,
        options: &["Par défaut (origine)", "Net", "Max", "Auto", "Brut", "RR"],
        default: 0,
    },
    SettingSpec {
        id: SettingId::PathTracing,
        label: "Path tracing",
        when: When::Reset,
        control: Control::Choice,
        options: &["Désactivé", "Allégé", "Complet"],
        default: 0,
    },
    SettingSpec {
        id: SettingId::StandaloneRtao,
        label: "RTAO autonome",
        when: When::Reset,
        control: Control::Toggle,
        options: OFF_ON,
        default: 0,
    },
    SettingSpec {
        id: SettingId::RtDistantFull,
        label: "Ombres RT lointaines pleine résolution",
        when: When::Now,
        control: Control::Toggle,
        options: OFF_ON,
        default: 0,
    },
    game_row!(RrPreset, Choice, "Préréglage Ray Reconstruction"),
    SettingSpec {
        id: SettingId::RrMode,
        label: "Mode Ray Reconstruction",
        when: When::Reset,
        control: Control::Choice,
        options: &["Auto", "DLAA", "Qualité", "Équilibré", "Performance", "Ultra performance"],
        default: 0,
    },
    SettingSpec {
        id: SettingId::FrameGen,
        label: "Génération d'images",
        when: When::Reset,
        control: Control::Choice,
        options: &["Désactivé", "2×", "3×", "4×", "5×", "6×"],
        default: 0,
    },
    SettingSpec {
        id: SettingId::StreamlineFg,
        label: "Moteur de génération d'images",
        when: When::Start,
        control: Control::Choice,
        options: &[
            FgBackend::Auto.label(),
            FgBackend::Off.label(),
            FgBackend::DlssStreamline.label(),
            FgBackend::DlssNgx.label(),
            FgBackend::Fsr.label(),
            FgBackend::Xess.label(),
            FgBackend::Mvfg.label(),
        ],
        default: 0,
    },
    SettingSpec {
        id: SettingId::FgCamera,
        label: "Mode caméra FG",
        when: When::Now,
        control: Control::Choice,
        options: &["Projection", "Réelle (par défaut)"],
        default: 1,
    },
    SettingSpec {
        id: SettingId::Reflex,
        label: "Réduction de latence",
        when: When::Now,
        control: Control::Choice,
        options: &["Désactivé", "Activé", "Activé + Boost", "Frame Warp"],
        default: 1,
    },
    SettingSpec {
        id: SettingId::Refresh,
        label: "Limite d'images par seconde",
        when: When::Now,
        control: Control::Choice,
        options: &["Illimité", "30 FPS", "40 FPS", "60 FPS", "120 FPS", "240 FPS"],
        default: 0,
    },
    SettingSpec {
        id: SettingId::Hdr,
        label: "Sortie HDR",
        when: When::Start,
        control: Control::Toggle,
        options: OFF_ON,
        default: 0,
    },
    game_row!(Exposure, Slider, "Exposition (EV)"),
    SettingSpec {
        id: SettingId::HdrPeak,
        label: "Luminosité maximale",
        when: When::Now,
        control: Control::Slider,
        options: &[
            "400 nits", "500 nits", "600 nits", "700 nits", "800 nits", "900 nits", "1000 nits", "1100 nits",
            "1200 nits", "1300 nits", "1400 nits", "1500 nits", "1600 nits", "1700 nits", "1800 nits", "1900 nits",
            "2000 nits", "2100 nits", "2200 nits", "2300 nits", "2400 nits", "2500 nits", "2600 nits", "2700 nits",
            "2800 nits", "2900 nits", "3000 nits", "3100 nits", "3200 nits", "3300 nits", "3400 nits", "3500 nits",
            "3600 nits", "3700 nits", "3800 nits", "3900 nits", "4000 nits", "4100 nits", "4200 nits", "4300 nits",
            "4400 nits", "4500 nits", "4600 nits", "4700 nits", "4800 nits", "4900 nits", "5000 nits", "5100 nits",
            "5200 nits", "5300 nits", "5400 nits", "5500 nits", "5600 nits", "5700 nits", "5800 nits", "5900 nits",
            "6000 nits", "6100 nits", "6200 nits", "6300 nits", "6400 nits", "6500 nits", "6600 nits", "6700 nits",
            "6800 nits", "6900 nits", "7000 nits", "7100 nits", "7200 nits", "7300 nits", "7400 nits", "7500 nits",
            "7600 nits", "7700 nits", "7800 nits", "7900 nits", "8000 nits", "8100 nits", "8200 nits", "8300 nits",
            "8400 nits", "8500 nits", "8600 nits", "8700 nits", "8800 nits", "8900 nits", "9000 nits", "9100 nits",
            "9200 nits", "9300 nits", "9400 nits", "9500 nits", "9600 nits", "9700 nits", "9800 nits", "9900 nits",
            "10000 nits",
            "Écran",
        ],
        default: 97,
    },
    SettingSpec {
        id: SettingId::Sharpening,
        label: "Netteté",
        when: When::Now,
        control: Control::Slider,
        options: &["Désactivé", "0.1", "0.2", "0.3", "0.4", "0.5", "0.6", "0.7", "0.8", "0.9", "1.0"],
        default: 0,
    },
    SettingSpec {
        id: SettingId::TextureDetail,
        label: "Détail des textures",
        when: When::Now,
        control: Control::Choice,
        options: &["Complet", "1 niveau en moins", "2 niveaux en moins"],
        default: 0,
    },
    SettingSpec {
        id: SettingId::MotionBlur,
        label: "Flou de mouvement",
        when: When::Reset,
        control: Control::Choice,
        options: &["Désactivé", "25%", "50%", "75%", "100%", "150%", "200%"],
        default: 4,
    },
    game_row!(HudPlacement, Choice, "Position du HUD"),
    game_row!(HudScale, Slider, "Échelle du HUD"),
    game_row!(Language, Choice, "Langue"),
    SettingSpec {
        id: SettingId::PerfHud,
        label: "Compteur de FPS",
        when: When::Now,
        control: Control::Choice,
        options: &["Désactivé", "Compact", "Détaillé"],
        default: value::HUD_COMPACT,
    },
    SettingSpec {
        id: SettingId::OpenBindings,
        label: OPEN_BINDINGS_LABEL,
        when: When::Now,
        control: Control::Button,
        options: &[""],
        default: 0,
    },
    SettingSpec {
        id: SettingId::Prompts,
        label: "Icônes des boutons",
        when: When::Now,
        control: Control::Choice,
        options: &["Auto", "Xbox", "PlayStation", "Clavier", "Steam"],
        default: 0,
    },
    SettingSpec {
        id: SettingId::ReduceMotion,
        label: "Réduire les animations",
        when: When::Now,
        control: Control::Toggle,
        options: OFF_ON,
        default: 0,
    },
    SettingSpec {
        id: SettingId::BootHint,
        label: "Rappel au démarrage",
        when: When::Now,
        control: Control::Toggle,
        options: OFF_ON,
        default: 1,
    },
    SettingSpec {
        id: SettingId::PadChord,
        label: "Ouvrir à la manette",
        when: When::Now,
        control: Control::Toggle,
        options: OFF_ON,
        default: 1,
    },
    SettingSpec {
        id: SettingId::FrameWarp,
        label: "Reflex 2 Frame Warp (Exp.)",
        when: When::Start,
        control: Control::Toggle,
        options: OFF_ON,
        default: 0,
    },
    SettingSpec {
        id: SettingId::DlssNr,
        label: "DLSS 5 Rendu neuronal (Exp.)",
        when: When::Start,
        control: Control::Toggle,
        options: OFF_ON,
        default: 0,
    },
    SettingSpec {
        id: SettingId::HdrPaperWhite,
        label: "Luminosité générale",
        when: When::Now,
        control: Control::Slider,
        options: &[
            "80 nits", "100 nits", "120 nits", "150 nits", "180 nits", "200 nits", "203 nits",
            "220 nits", "250 nits", "300 nits", "350 nits", "400 nits", "450 nits", "500 nits",
        ],
        default: 6,
    },
    SettingSpec {
        id: SettingId::KbmEnabled,
        label: "Souris et clavier",
        when: When::Now,
        control: Control::Toggle,
        options: OFF_ON,
        default: 1,
    },
    SettingSpec {
        id: SettingId::KeyboardDriving,
        label: "Conduite au clavier",
        when: When::Now,
        control: Control::Toggle,
        options: OFF_ON,
        default: 0,
    },
    SettingSpec {
        id: SettingId::HeatHaze,
        label: "Ondes de chaleur",
        when: When::Now,
        control: Control::Toggle,
        options: OFF_ON,
        default: 1,
    },
    SettingSpec {
        id: SettingId::DepthOfField,
        label: "Profondeur de champ",
        when: When::Now,
        control: Control::Toggle,
        options: OFF_ON,
        default: 1,
    },
    SettingSpec {
        id: SettingId::Vignette,
        label: "Vignettage",
        when: When::Now,
        control: Control::Toggle,
        options: OFF_ON,
        default: 1,
    },
    SettingSpec {
        id: SettingId::Resolution,
        label: "Résolution",
        when: When::Start,
        control: Control::Choice,
        options: &["Comme l'écran", "5120x2160", "3840x2160", "5120x1440", "3840x1600", "3440x1440", "2560x1600", "2560x1440", "2560x1080", "1920x1200", "1920x1080", "1664x936", "1280x720"],
        default: 0,
    },
    SettingSpec {
        id: SettingId::Vsync,
        label: "Synchronisation verticale",
        when: When::Now,
        control: Control::Toggle,
        options: OFF_ON,
        default: 0,
    },
    game_row!(VramLimit, Choice, "Limite de mémoire vidéo"),
    game_row!(NvapiCvv, Choice, "VRAM visible par le CPU (NVAPI CVV)"),
    SettingSpec {
        id: SettingId::RtGiUltra,
        label: "GI ray tracing Ultra",
        when: When::Reset,
        control: Control::Toggle,
        options: OFF_ON,
        default: 0,
    },
    SettingSpec {
        id: SettingId::ControlPreset,
        label: "Préréglage clavier et souris",
        when: When::Now,
        control: Control::Choice,
        options: &["D'origine", "Vodka", "Classique", "Personnalisé"],
        default: 0,
    },
    SettingSpec {
        id: SettingId::FirstPerson,
        label: "Première personne",
        when: When::Now,
        control: Control::Toggle,
        options: OFF_ON,
        default: 0,
    },
    SettingSpec {
        id: SettingId::TouchpadMap,
        label: "Gestes DualSense sur la carte",
        when: When::Now,
        control: Control::Toggle,
        options: OFF_ON,
        default: 1,
    },
    SettingSpec {
        id: SettingId::PadFirstPerson,
        label: "Raccourci première personne",
        when: When::Now,
        control: Control::Choice,
        options: &["Désactivé", "Carré / X + croix bas", "L3 + R3", "Poignée droite Steam"],
        default: value::PAD_FIRST_PERSON_OFF,
    },
    SettingSpec {
        id: SettingId::WindowMode,
        label: "Mode de fenêtre",
        when: When::Now,
        control: Control::Choice,
        options: &["Fenêtre sans bordure", "Plein écran", "Fenêtré"],
        default: value::WINDOW_BORDERLESS,
    },
    SettingSpec {
        id: SettingId::HdrBrightness,
        label: "Luminosité HDR",
        when: When::Now,
        control: Control::Slider,
        options: &[
            "0.50", "0.55", "0.60", "0.65", "0.70", "0.75", "0.80", "0.85", "0.90", "0.95", "1.00",
            "1.05", "1.10", "1.15", "1.20", "1.25", "1.30", "1.35", "1.40", "1.45", "1.50", "1.55",
            "1.60", "1.65", "1.70", "1.75", "1.80", "1.85", "1.90", "1.95", "2.00", "0.25", "2.50",
            "3.00", "4.00",
        ],
        default: value::HDR_BRIGHTNESS_NEUTRAL,
    },
    SettingSpec {
        id: SettingId::SharpenMode,
        label: "Mode de netteté",
        when: When::Now,
        control: Control::Choice,
        options: &["NVIDIA NIS", "FidelityFX CAS"],
        default: value::SHARPEN_CAS,
    },
    SettingSpec {
        id: SettingId::DsTriggers,
        label: "Gâchettes adaptatives",
        when: When::Now,
        control: Control::Toggle,
        options: OFF_ON,
        default: 1,
    },
    SettingSpec {
        id: SettingId::DsHaptics,
        label: "Retour haptique",
        when: When::Now,
        control: Control::Toggle,
        options: OFF_ON,
        default: 1,
    },
    SettingSpec {
        id: SettingId::DsPs5Feel,
        label: "Sensations PS5 DualSense",
        when: When::Start,
        control: Control::Choice,
        options: &["Auto", "Activé", "Désactivé"],
        default: 0,
    },
    SettingSpec {
        id: SettingId::Achievements,
        label: "Succès",
        when: When::Now,
        control: Control::Toggle,
        options: OFF_ON,
        default: 1,
    },
    SettingSpec {
        id: SettingId::AimVignette,
        label: "Vignettage visée et vitesse",
        when: When::Start,
        control: Control::Toggle,
        options: OFF_ON,
        default: 1,
    },
    SettingSpec {
        id: SettingId::PerfOverlayStyle,
        label: "Style du moniteur FPS",
        when: When::Now,
        control: Control::Choice,
        options: &["Moderne", "Classique (v0.6.3)"],
        default: value::PERF_STYLE_MODERN,
    },
    SettingSpec {
        id: SettingId::OverlayStyle,
        label: "Style du menu F10",
        when: When::Now,
        control: Control::Choice,
        options: &["Moderne (v0.8)", "Classique (ancien OG)"],
        default: value::OVERLAY_STYLE_MODERN,
    },
    SettingSpec {
        id: SettingId::PerfCorner,
        label: "Position du compteur",
        when: When::Now,
        control: Control::Choice,
        options: &["Haut droite", "Haut centre", "Haut gauche", "Bas droite", "Bas gauche"],
        default: value::CORNER_TOP_RIGHT,
    },
    SettingSpec {
        id: SettingId::ShaderToast,
        label: "Message des shaders",
        when: When::Now,
        control: Control::Toggle,
        options: OFF_ON,
        default: value::ON,
    },
    SettingSpec {
        id: SettingId::WeatherFix,
        label: "Correctif météo saisonnière",
        when: When::Start,
        control: Control::Toggle,
        options: OFF_ON,
        default: 1,
    },
    SettingSpec {
        id: SettingId::RainFix,
        label: "Correctif pluie en exploration",
        when: When::Now,
        control: Control::Toggle,
        options: OFF_ON,
        default: 1,
    },
    SettingSpec {
        id: SettingId::FirstPersonFov,
        label: "FOV première personne (Expérimental)",
        when: When::Now,
        control: Control::Slider,
        options: &["Désactivé", "60°", "61°", "62°", "63°", "64°", "65°", "66°", "67°", "68°", "69°", "70°", "71°", "72°", "73°", "74°", "75°", "76°", "77°", "78°", "79°", "80°", "81°", "82°", "83°", "84°", "85°", "86°", "87°", "88°", "89°", "90°", "91°", "92°", "93°", "94°", "95°", "96°", "97°", "98°", "99°", "100°", "101°", "102°", "103°", "104°", "105°", "106°", "107°", "108°", "109°", "110°", "111°", "112°", "113°", "114°", "115°", "116°", "117°", "118°", "119°", "120°"],
        default: 0,
    },
    SettingSpec {
        id: SettingId::LookSensitivity,
        label: "Sensibilité de la souris",
        when: When::Now,
        control: Control::Choice,
        options: &["0.25", "0.5", "0.75", "1.0", "1.25", "1.5", "2.0", "3.0"],
        default: 3,
    },
    SettingSpec {
        id: SettingId::InvertY,
        label: "Inverser l'axe vertical",
        when: When::Now,
        control: Control::Toggle,
        options: OFF_ON,
        default: 0,
    },
    SettingSpec {
        id: SettingId::WheelInvert,
        label: "Inverser la molette",
        when: When::Now,
        control: Control::Toggle,
        options: OFF_ON,
        default: 0,
    },
    SettingSpec {
        id: SettingId::VehicleAutoCenter,
        label: "Recentrage caméra véhicule",
        when: When::Now,
        control: Control::Choice,
        options: &["Activé", "Auto (1.5 s)", "Désactivé"],
        default: 0,
    },
    SettingSpec {
        id: SettingId::MixedInput,
        label: "Entrées mixtes",
        when: When::Now,
        control: Control::Toggle,
        options: OFF_ON,
        default: 1,
    },
    SettingSpec {
        id: SettingId::TextureBias,
        label: "Douceur des surfaces",
        when: When::Now,
        control: Control::Choice,
        options: &["Auto", "0", "0.25", "0.5", "0.75", "1", "1.25", "1.5", "2"],
        default: 0,
    },
    SettingSpec {
        id: SettingId::ViewDistance,
        label: "Distance d'affichage",
        when: When::Now,
        control: Control::Choice,
        options: &["75%", "100%", "125%", "150%"],
        default: 1,
    },
    SettingSpec {
        id: SettingId::SoftShadows,
        label: "Ombres douces",
        when: When::Reset,
        control: Control::Choice,
        options: &["Par défaut", "Bas", "Moyen", "Élevé", "Ultra"],
        default: 0,
    },
    SettingSpec {
        id: SettingId::LodScale,
        label: "Échelle du niveau de détail",
        when: When::Now,
        control: Control::Choice,
        options: &["Par défaut", "0.25", "0.5", "0.75", "1", "1.5", "2", "4"],
        default: 0,
    },
    SettingSpec {
        id: SettingId::Aniso16,
        label: "Filtrage anisotrope 16x",
        when: When::Start,
        control: Control::Toggle,
        options: OFF_ON,
        default: 1,
    },
    SettingSpec {
        id: SettingId::HairTileShadows,
        label: "Ombres des cheveux",
        when: When::Start,
        control: Control::Toggle,
        options: OFF_ON,
        default: 1,
    },
    SettingSpec {
        id: SettingId::TreeTessellation,
        label: "Tessellation des arbres",
        when: When::Start,
        control: Control::Toggle,
        options: OFF_ON,
        default: 0,
    },
    SettingSpec {
        id: SettingId::DirectionalShadowQuality,
        label: "Qualité des ombres du soleil",
        when: When::Reset,
        control: Control::Choice,
        options: &["Par défaut", "Bas", "Moyen", "Élevé", "Ultra"],
        default: 0,
    },
    SettingSpec {
        id: SettingId::SunShadowSharpness,
        label: "Netteté des ombres du soleil",
        when: When::Now,
        control: Control::Choice,
        options: &["100%", "150%", "200%", "300%", "400%", "500%", "700%", "1000%", "2000%"],
        default: 0,
    },
    SettingSpec {
        id: SettingId::LocalShadowQuality,
        label: "Qualité des ombres locales",
        when: When::Reset,
        control: Control::Choice,
        options: &["Par défaut", "Bas", "Moyen", "Élevé", "Ultra"],
        default: 0,
    },
    SettingSpec {
        id: SettingId::VolumetricsQuality,
        label: "Qualité des volumétriques",
        when: When::Now,
        control: Control::Choice,
        options: &["Par défaut", "Bas", "Moyen", "Élevé", "Ultra"],
        default: 0,
    },
    SettingSpec {
        id: SettingId::ReflectionQuality,
        label: "Qualité des reflets",
        when: When::Reset,
        control: Control::Choice,
        options: &["Par défaut", "Bas", "Moyen", "Élevé", "Ultra"],
        default: 0,
    },
    SettingSpec {
        id: SettingId::WaterQuality,
        label: "Qualité de l'eau",
        when: When::Now,
        control: Control::Choice,
        options: &["Par défaut", "Bas", "Moyen", "Élevé", "Ultra"],
        default: 0,
    },
    SettingSpec {
        id: SettingId::CardBudget,
        label: "Budget mémoire graphique",
        when: When::Now,
        control: Control::Choice,
        options: &["Par défaut", "4096 Mo", "6144 Mo", "8192 Mo", "10240 Mo", "12288 Mo"],
        default: 0,
    },
    SettingSpec {
        id: SettingId::ScalingMode,
        label: "Échelle de rendu du jeu",
        when: When::Reset,
        control: Control::Choice,
        options: &["Par défaut", "1/1", "1/2", "2/3", "3/4", "4/5", "5/6", "7/8", "9/10", "11/12", "14/15", "29/30"],
        default: 0,
    },
    SettingSpec {
        id: SettingId::Taa,
        label: "Anticrénelage temporel (TAA)",
        when: When::Reset,
        control: Control::Choice,
        options: &["Par défaut", "Désactivé", "Bas", "Élevé"],
        default: 0,
    },
    SettingSpec {
        id: SettingId::Gamma,
        label: "Gamma",
        when: When::Now,
        control: Control::Slider,
        options: &["0", "1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "11", "12", "13", "14", "15", "16", "17", "18", "19", "20", "21", "22", "23", "24", "25", "26", "27", "28", "29", "30"],
        default: 15,
    },
    SettingSpec {
        id: SettingId::StreamBudget,
        label: "Budget de streaming",
        when: When::Start,
        control: Control::Choice,
        options: &["Par défaut", "2000 Mo", "3000 Mo", "4000 Mo", "5000 Mo", "6000 Mo"],
        default: 0,
    },
    SettingSpec {
        id: SettingId::MotionBlurLimit,
        label: "Limite du flou de mouvement",
        when: When::Now,
        control: Control::Choice,
        options: &["4", "8", "12", "16", "24", "32"],
        default: 3,
    },
    SettingSpec {
        id: SettingId::FramePacing,
        label: "Cadencement des images",
        when: When::Now,
        control: Control::Choice,
        options: &["Manuel", "Auto (VRR)"],
        default: 0,
    },
    SettingSpec {
        id: SettingId::NoTearing,
        label: "Sans déchirure",
        when: When::Now,
        control: Control::Toggle,
        options: OFF_ON,
        default: 0,
    },
    SettingSpec {
        id: SettingId::SyncInterval,
        label: "Intervalle de synchro",
        when: When::Reset,
        control: Control::Choice,
        options: &["Par défaut", "1", "2", "3", "4"],
        default: 0,
    },
    SettingSpec {
        id: SettingId::BackgroundFps,
        label: "FPS en arrière-plan",
        when: When::Now,
        control: Control::Choice,
        options: &["Sans limite", "10", "15", "20", "30", "40", "45", "60", "90", "120", "144", "165", "240"],
        default: 4,
    },
    SettingSpec {
        id: SettingId::HdrAuto,
        label: "HDR automatique",
        when: When::Start,
        control: Control::Toggle,
        options: OFF_ON,
        default: 1,
    },
    SettingSpec {
        id: SettingId::HdrTonemap,
        label: "Mappage tonal HDR",
        when: When::Now,
        control: Control::Choice,
        options: &["Jeu", "Désactivé", "RenoDRT", "RenoDX", "PsychoV", "ACES", "DICE", "Reinhard"],
        default: 0,
    },
    SettingSpec {
        id: SettingId::DsHapticsGain,
        label: "Gain haptique DualSense",
        when: When::Now,
        control: Control::Choice,
        options: &["-12 dB", "-11 dB", "-10 dB", "-9 dB", "-8 dB", "-7 dB", "-6 dB", "-5 dB", "-4 dB", "-3 dB", "-2 dB", "-1 dB", "0 dB", "+1 dB", "+2 dB", "+3 dB", "+4 dB", "+5 dB", "+6 dB", "+7 dB", "+8 dB", "+9 dB", "+10 dB", "+11 dB", "+12 dB"],
        default: 12,
    },
    SettingSpec {
        id: SettingId::DsTriggerStrength,
        label: "Force des gâchettes DualSense",
        when: When::Now,
        control: Control::Choice,
        options: &["0%", "5%", "10%", "15%", "20%", "25%", "30%", "35%", "40%", "45%", "50%", "55%", "60%", "65%", "70%", "75%", "80%", "85%", "90%", "95%", "100%"],
        default: 20,
    },
    SettingSpec {
        id: SettingId::DsTriggerRumble,
        label: "Vibration gâchettes DualSense",
        when: When::Now,
        control: Control::Toggle,
        options: OFF_ON,
        default: 1,
    },
    SettingSpec {
        id: SettingId::DsSpeaker,
        label: "Haut-parleur DualSense",
        when: When::Now,
        control: Control::Toggle,
        options: OFF_ON,
        default: 1,
    },
    SettingSpec {
        id: SettingId::DsSpeakerGain,
        label: "Gain haut-parleur DualSense",
        when: When::Now,
        control: Control::Choice,
        options: &["-12 dB", "-11 dB", "-10 dB", "-9 dB", "-8 dB", "-7 dB", "-6 dB", "-5 dB", "-4 dB", "-3 dB", "-2 dB", "-1 dB", "0 dB", "+1 dB", "+2 dB", "+3 dB", "+4 dB", "+5 dB", "+6 dB", "+7 dB", "+8 dB", "+9 dB", "+10 dB", "+11 dB", "+12 dB"],
        default: 12,
    },
    SettingSpec {
        id: SettingId::DsPoliceRadio,
        label: "Radio police DualSense",
        when: When::Now,
        control: Control::Toggle,
        options: OFF_ON,
        default: 1,
    },
    SettingSpec {
        id: SettingId::DsLightbar,
        label: "Barre lumineuse DualSense",
        when: When::Now,
        control: Control::Toggle,
        options: OFF_ON,
        default: 1,
    },
    SettingSpec {
        id: SettingId::HudSpecs,
        label: "Config système dans le HUD",
        when: When::Now,
        control: Control::Toggle,
        options: OFF_ON,
        default: 0,
    },
    SettingSpec {
        id: SettingId::DlssNrIntensity,
        label: "Intensité DLSS 5",
        when: When::Now,
        control: Control::Choice,
        options: &["0%", "5%", "10%", "15%", "20%", "25%", "30%", "35%", "40%", "45%", "50%", "55%", "60%", "65%", "70%", "75%", "80%", "85%", "90%", "95%", "100%"],
        default: 20,
    },
    SettingSpec {
        id: SettingId::DlssNrStructure,
        label: "Structure DLSS 5",
        when: When::Now,
        control: Control::Choice,
        options: &["0%", "5%", "10%", "15%", "20%", "25%", "30%", "35%", "40%", "45%", "50%", "55%", "60%", "65%", "70%", "75%", "80%", "85%", "90%", "95%", "100%"],
        default: 10,
    },
    SettingSpec {
        id: SettingId::DlssNrTone,
        label: "Tonalité DLSS 5",
        when: When::Now,
        control: Control::Choice,
        options: &["0%", "5%", "10%", "15%", "20%", "25%", "30%", "35%", "40%", "45%", "50%", "55%", "60%", "65%", "70%", "75%", "80%", "85%", "90%", "95%", "100%"],
        default: 10,
    },
    SettingSpec {
        id: SettingId::DlssNrSkin,
        label: "Peau DLSS 5",
        when: When::Now,
        control: Control::Choice,
        options: &["0%", "5%", "10%", "15%", "20%", "25%", "30%", "35%", "40%", "45%", "50%", "55%", "60%", "65%", "70%", "75%", "80%", "85%", "90%", "95%", "100%"],
        default: 10,
    },
    SettingSpec {
        id: SettingId::DlssNrBuild,
        label: "Version du modèle DLSS 5",
        when: When::Start,
        control: Control::Choice,
        options: &["Auto", "FP8", "FP16"],
        default: 0,
    },
    SettingSpec {
        id: SettingId::FrameWarpWithFg,
        label: "Frame Warp avec génération",
        when: When::Reset,
        control: Control::Toggle,
        options: OFF_ON,
        default: 0,
    },
    SettingSpec {
        id: SettingId::MfgUnlocker,
        label: "Déblocage multi-génération",
        when: When::Start,
        control: Control::Choice,
        options: &["Auto", "Désactivé"],
        default: 0,
    },
    SettingSpec {
        id: SettingId::WaterDisturberOrder,
        label: "Ordre des perturbations d'eau",
        when: When::Start,
        control: Control::Toggle,
        options: OFF_ON,
        default: 1,
    },
    SettingSpec {
        id: SettingId::LegacyAudioClamp,
        label: "Tampon audio d'origine",
        when: When::Start,
        control: Control::Toggle,
        options: OFF_ON,
        default: 0,
    },
    SettingSpec {
        id: SettingId::GraphicsPreset,
        label: "Profil graphique",
        when: When::Reset,
        control: Control::Choice,
        options: PRESET_CHOICES,
        default: 0,
    },
    SettingSpec {
        id: SettingId::RawTweaks,
        label: "Réglages moteur bruts",
        when: When::Now,
        control: Control::Toggle,
        options: OFF_ON,
        default: 0,
    },
    SettingSpec {
        id: SettingId::RawAmbientLightingQuality,
        label: "Qualité éclairage ambiant",
        when: When::Reset,
        control: Control::Choice,
        options: &["Défaut du jeu", "Bas", "Moyen", "Élevé", "Ultra"],
        default: 0,
    },
    SettingSpec {
        id: SettingId::RawDesiredFps,
        label: "Fréquence d'images visée",
        when: When::Start,
        control: Control::Choice,
        options: &["Défaut du jeu", "30", "40", "60"],
        default: 0,
    },
    SettingSpec {
        id: SettingId::RawGlobalIlluminationQuality,
        label: "Qualité illumination globale",
        when: When::Reset,
        control: Control::Choice,
        options: &["Défaut du jeu", "Bas", "Moyen", "Élevé", "Ultra"],
        default: 0,
    },
    SettingSpec {
        id: SettingId::RawGraphicsQualityPreset,
        label: "Préréglage qualité graphique",
        when: When::Reset,
        control: Control::Choice,
        options: &["Défaut du jeu", "0", "1", "2", "3"],
        default: 0,
    },
    SettingSpec {
        id: SettingId::RawLightingQuality,
        label: "Qualité de l'éclairage",
        when: When::Now,
        control: Control::Choice,
        options: &["Défaut du jeu", "Bas", "Moyen", "Élevé", "Ultra"],
        default: 0,
    },
    SettingSpec {
        id: SettingId::RawMirrorQuality,
        label: "Qualité des miroirs",
        when: When::Reset,
        control: Control::Choice,
        options: &["Défaut du jeu", "Bas", "Moyen", "Élevé", "Ultra"],
        default: 0,
    },
    SettingSpec {
        id: SettingId::RawParticleQuality,
        label: "Qualité des particules",
        when: When::Now,
        control: Control::Choice,
        options: &["Défaut du jeu", "Bas", "Moyen", "Élevé", "Ultra"],
        default: 0,
    },
    SettingSpec {
        id: SettingId::RawSubsurfaceScatterQuality,
        label: "Diffusion sous-surface",
        when: When::Reset,
        control: Control::Choice,
        options: &["Défaut du jeu", "Bas", "Moyen", "Élevé", "Ultra"],
        default: 0,
    },
    SettingSpec {
        id: SettingId::RawTessellation,
        label: "Tessellation",
        when: When::Start,
        control: Control::Choice,
        options: &["Défaut du jeu", "Bas", "Moyen", "Élevé", "Ultra"],
        default: 0,
    },
    SettingSpec {
        id: SettingId::RawTextureQuality,
        label: "Qualité des textures",
        when: When::Start,
        control: Control::Choice,
        options: &["Défaut du jeu", "Bas", "Moyen", "Élevé", "Ultra"],
        default: 0,
    },
    SettingSpec {
        id: SettingId::RawAsyncComputeEnabled,
        label: "Calcul asynchrone",
        when: When::Start,
        control: Control::Choice,
        options: &["Défaut du jeu", "Désactivé", "Activé"],
        default: 0,
    },
    SettingSpec {
        id: SettingId::RawAlphaTransmission,
        label: "Lumière à travers surfaces fines",
        when: When::Now,
        control: Control::Choice,
        options: &["Défaut du jeu", "Bas", "Moyen", "Élevé", "Ultra"],
        default: 0,
    },
    SettingSpec {
        id: SettingId::RawBvhQuality,
        label: "Qualité BVH RT",
        when: When::Reset,
        control: Control::Choice,
        options: &["Défaut du jeu", "Bas", "Moyen", "Élevé", "Ultra", "Ultra+ (palier 4)"],
        default: 0,
    },
    SettingSpec {
        id: SettingId::RawDamageModelsEnabled,
        label: "Modèles de dégâts",
        when: When::Now,
        control: Control::Choice,
        options: &["Défaut du jeu", "Désactivé", "Activé"],
        default: 0,
    },
    SettingSpec {
        id: SettingId::RawDecalQuality,
        label: "Qualité des décalques",
        when: When::Now,
        control: Control::Choice,
        options: &["Défaut du jeu", "Bas", "Moyen", "Élevé", "Ultra"],
        default: 0,
    },
    SettingSpec {
        id: SettingId::RawDecorationResolutionShift,
        label: "Décalage textures de décor",
        when: When::Reset,
        control: Control::Choice,
        options: &["Défaut du jeu", "0", "1", "2", "3"],
        default: 0,
    },
    SettingSpec {
        id: SettingId::RawDeepsurfaceQuality,
        label: "Qualité surfaces profondes",
        when: When::Reset,
        control: Control::Choice,
        options: &["Défaut du jeu", "Bas", "Moyen", "Élevé", "Ultra"],
        default: 0,
    },
    SettingSpec {
        id: SettingId::RawDirectionalScreenSpaceShadowQuality,
        label: "Ombres écran du soleil",
        when: When::Now,
        control: Control::Choice,
        options: &["Défaut du jeu", "0", "1", "2", "3"],
        default: 0,
    },
    SettingSpec {
        id: SettingId::RawFurDisplayQuality,
        label: "Qualité d'affichage fourrure",
        when: When::Now,
        control: Control::Choice,
        options: &["Défaut du jeu", "Bas", "Moyen", "Élevé", "Ultra"],
        default: 0,
    },
    SettingSpec {
        id: SettingId::RawGrassLod,
        label: "Distance de détail de l'herbe",
        when: When::Now,
        control: Control::Choice,
        options: &["Défaut du jeu", "0.25", "0.5", "0.75", "1", "1.5", "2", "4"],
        default: 0,
    },
    SettingSpec {
        id: SettingId::RawHairGpuMemoryBudget,
        label: "Budget mémoire cheveux",
        when: When::Start,
        control: Control::Choice,
        options: &["Défaut du jeu", "Bas", "Moyen", "Élevé", "Ultra"],
        default: 0,
    },
    SettingSpec {
        id: SettingId::RawHairSimulationQuality,
        label: "Qualité simulation cheveux",
        when: When::Now,
        control: Control::Choice,
        options: &["Défaut du jeu", "Bas", "Moyen", "Élevé", "Ultra"],
        default: 0,
    },
    SettingSpec {
        id: SettingId::RawTexLodScaleGlobal,
        label: "Distance textures, tout",
        when: When::Now,
        control: Control::Choice,
        options: &["Défaut du jeu", "0.25", "0.5", "0.75", "1", "1.5", "2", "4"],
        default: 0,
    },
    SettingSpec {
        id: SettingId::RawTexLodScaleMatHigh,
        label: "Distance textures, mat. haut",
        when: When::Now,
        control: Control::Choice,
        options: &["Défaut du jeu", "0.0625", "0.125", "0.1875", "0.25", "0.375", "0.5", "1"],
        default: 0,
    },
    SettingSpec {
        id: SettingId::RawTexLodScaleMatMed,
        label: "Distance textures, mat. moyen",
        when: When::Now,
        control: Control::Choice,
        options: &["Défaut du jeu", "0.125", "0.25", "0.375", "0.5", "0.75", "1", "2"],
        default: 0,
    },
    SettingSpec {
        id: SettingId::RawTexLodScaleMatLow,
        label: "Distance textures, mat. bas",
        when: When::Now,
        control: Control::Choice,
        options: &["Défaut du jeu", "0.25", "0.5", "0.75", "1", "1.5", "2", "4"],
        default: 0,
    },
    SettingSpec {
        id: SettingId::RawTexLodScaleBuildings,
        label: "Distance textures, bâtiments",
        when: When::Now,
        control: Control::Choice,
        options: &["Défaut du jeu", "0.25", "0.5", "0.75", "1", "1.5", "2", "4"],
        default: 0,
    },
    SettingSpec {
        id: SettingId::RawTexLodScaleObjects,
        label: "Distance textures, objets",
        when: When::Now,
        control: Control::Choice,
        options: &["Défaut du jeu", "0.25", "0.5", "0.75", "1", "1.5", "2", "4"],
        default: 0,
    },
    SettingSpec {
        id: SettingId::RawTexLodScaleHd,
        label: "Distance textures, modèles HD",
        when: When::Now,
        control: Control::Choice,
        options: &["Défaut du jeu", "0.25", "0.5", "0.75", "1", "1.5", "2", "4"],
        default: 0,
    },
    SettingSpec {
        id: SettingId::RawTexLodScaleOrphanHd,
        label: "Distance textures, HD isolés",
        when: When::Now,
        control: Control::Choice,
        options: &["Défaut du jeu", "0.25", "0.5", "0.75", "1", "1.5", "2", "4"],
        default: 0,
    },
    SettingSpec {
        id: SettingId::RawTexLodScaleLod,
        label: "Distance textures, lointain",
        when: When::Now,
        control: Control::Choice,
        options: &["Défaut du jeu", "0.5", "1", "1.5", "2", "3", "4", "8"],
        default: 0,
    },
    SettingSpec {
        id: SettingId::RawTexLodScaleSlod1,
        label: "Distance textures, loin 1",
        when: When::Now,
        control: Control::Choice,
        options: &["Défaut du jeu", "1", "2", "3", "4", "6", "8", "16"],
        default: 0,
    },
    SettingSpec {
        id: SettingId::RawTexLodScaleSlod2,
        label: "Distance textures, loin 2",
        when: When::Now,
        control: Control::Choice,
        options: &["Défaut du jeu", "2", "4", "6", "8", "12", "16", "32"],
        default: 0,
    },
    SettingSpec {
        id: SettingId::RawTexLodScaleSlod3,
        label: "Distance textures, loin 3",
        when: When::Now,
        control: Control::Choice,
        options: &["Défaut du jeu", "4", "8", "12", "16", "24", "32", "64"],
        default: 0,
    },
    SettingSpec {
        id: SettingId::RawTexLodScaleSlod4,
        label: "Distance textures, loin 4",
        when: When::Now,
        control: Control::Choice,
        options: &["Défaut du jeu", "8", "16", "24", "32", "48", "64", "128"],
        default: 0,
    },
    SettingSpec {
        id: SettingId::RawSmallCullThreshold,
        label: "Taille d'élagage petits objets",
        when: When::Now,
        control: Control::Choice,
        options: &["Défaut du jeu", "0", "0.5", "1", "2", "4"],
        default: 0,
    },
    SettingSpec {
        id: SettingId::RawMaxTexUpgradesPerFrame,
        label: "Mises à niveau texture/image",
        when: When::Now,
        control: Control::Choice,
        options: &["Défaut du jeu", "1", "2", "5", "10", "20", "40"],
        default: 0,
    },
    SettingSpec {
        id: SettingId::RawTextureStreamingQuality,
        label: "Qualité streaming textures",
        when: When::Reset,
        control: Control::Choice,
        options: &["Défaut du jeu", "Bas", "Moyen", "Élevé", "Ultra"],
        default: 0,
    },
    SettingSpec {
        id: SettingId::RawLensFlaresScreenResDivExponent,
        label: "Décalage résolution halos",
        when: When::Reset,
        control: Control::Choice,
        options: &["Défaut du jeu", "0", "1", "2", "3", "4"],
        default: 0,
    },
    SettingSpec {
        id: SettingId::RawParticleLightingQuality,
        label: "Qualité éclairage particules",
        when: When::Reset,
        control: Control::Choice,
        options: &["Défaut du jeu", "Bas", "Moyen", "Élevé", "Ultra"],
        default: 0,
    },
    SettingSpec {
        id: SettingId::RawPedMaxTextureQuality,
        label: "Limite textures personnages",
        when: When::Now,
        control: Control::Choice,
        options: &["Défaut du jeu", "Bas", "Moyen", "Élevé", "Ultra"],
        default: 0,
    },
    SettingSpec {
        id: SettingId::RawPedPropMaxTextureQuality,
        label: "Limite textures accessoires",
        when: When::Now,
        control: Control::Choice,
        options: &["Défaut du jeu", "Bas", "Moyen", "Élevé", "Ultra"],
        default: 0,
    },
    SettingSpec {
        id: SettingId::RawPomQuality,
        label: "Qualité occlusion parallaxe",
        when: When::Now,
        control: Control::Choice,
        options: &["Défaut du jeu", "Bas", "Moyen", "Élevé", "Ultra"],
        default: 0,
    },
    SettingSpec {
        id: SettingId::RawRtDirectionalShadows,
        label: "Ombres du soleil ray tracing",
        when: When::Start,
        control: Control::Choice,
        options: &["Défaut du jeu", "Bas", "Moyen", "Élevé", "Ultra"],
        default: 0,
    },
    SettingSpec {
        id: SettingId::RawRtLocalShadows,
        label: "Ombres locales ray tracing",
        when: When::Start,
        control: Control::Choice,
        options: &["Défaut du jeu", "Bas", "Moyen", "Élevé", "Ultra"],
        default: 0,
    },
    SettingSpec {
        id: SettingId::RawRtLodLightShadows,
        label: "Lumières lointaines ray tracing",
        when: When::Start,
        control: Control::Choice,
        options: &["Défaut du jeu", "Désactivé", "Activé"],
        default: 0,
    },
    SettingSpec {
        id: SettingId::RawRtDynamicShadows,
        label: "Ombres mobiles ray tracing",
        when: When::Start,
        control: Control::Choice,
        options: &["Défaut du jeu", "Désactivé", "Activé"],
        default: 0,
    },
    SettingSpec {
        id: SettingId::RawShadowAlphaShadowQuality,
        label: "Qualité ombres translucides",
        when: When::Now,
        control: Control::Choice,
        options: &["Défaut du jeu", "Bas", "Moyen", "Élevé", "Ultra"],
        default: 0,
    },
    SettingSpec {
        id: SettingId::RawShadowAlphaTintedShadows,
        label: "Ombres translucides teintées",
        when: When::Now,
        control: Control::Choice,
        options: &["Défaut du jeu", "Désactivé", "Activé"],
        default: 0,
    },
    SettingSpec {
        id: SettingId::RawShadowGrassShadows,
        label: "Ombres de l'herbe",
        when: When::Now,
        control: Control::Choice,
        options: &["Défaut du jeu", "Bas", "Moyen", "Élevé", "Ultra"],
        default: 0,
    },
    SettingSpec {
        id: SettingId::RawShadowLongShadows,
        label: "Ombres longues",
        when: When::Now,
        control: Control::Choice,
        options: &["Défaut du jeu", "Désactivé", "Activé"],
        default: 0,
    },
    SettingSpec {
        id: SettingId::RawShadowParticleShadows,
        label: "Ombres des particules",
        when: When::Now,
        control: Control::Choice,
        options: &["Défaut du jeu", "Désactivé", "Activé"],
        default: 0,
    },
    SettingSpec {
        id: SettingId::RawSharpenIntensity,
        label: "Force de netteté (av.)",
        when: When::Now,
        control: Control::Choice,
        options: &["Défaut du jeu", "0", "0.25", "0.5", "0.75", "1", "1.25", "1.5", "2"],
        default: 0,
    },
    SettingSpec {
        id: SettingId::RawSsroSampleCount,
        label: "Échantillons espace écran",
        when: When::Now,
        control: Control::Choice,
        options: &["Défaut du jeu", "1", "2", "4", "8"],
        default: 0,
    },
    SettingSpec {
        id: SettingId::RawTransferQueuesEnabled,
        label: "Files de transfert",
        when: When::Start,
        control: Control::Choice,
        options: &["Défaut du jeu", "Désactivé", "Activé"],
        default: 0,
    },
    SettingSpec {
        id: SettingId::RawTreeQuality,
        label: "Qualité des arbres",
        when: When::Now,
        control: Control::Choice,
        options: &["Défaut du jeu", "Bas", "Moyen", "Élevé", "Ultra"],
        default: 0,
    },
    SettingSpec {
        id: SettingId::RawImposterQuality,
        label: "Qualité des imposteurs",
        when: When::Now,
        control: Control::Choice,
        options: &["Défaut du jeu", "Bas", "Moyen", "Élevé", "Ultra"],
        default: 0,
    },
    SettingSpec {
        id: SettingId::RawVehicleLodBias,
        label: "Biais de détail véhicules",
        when: When::Now,
        control: Control::Choice,
        options: &["Défaut du jeu", "-1", "-0.5", "0", "0.5", "1"],
        default: 0,
    },
    SettingSpec {
        id: SettingId::RawVehicleMaxTextureQuality,
        label: "Limite textures véhicules",
        when: When::Now,
        control: Control::Choice,
        options: &["Défaut du jeu", "Bas", "Moyen", "Élevé", "Ultra"],
        default: 0,
    },
    SettingSpec {
        id: SettingId::RawVehicleHdCount,
        label: "Véhicules haute définition",
        when: When::Now,
        control: Control::Choice,
        options: &["Défaut du jeu", "0", "1", "2", "3", "4", "6", "8"],
        default: 0,
    },
    SettingSpec {
        id: SettingId::RawVolumetricsLightingQuality,
        label: "Qualité éclairage volumétrique",
        when: When::Reset,
        control: Control::Choice,
        options: &["Défaut du jeu", "Bas", "Moyen", "Élevé", "Ultra"],
        default: 0,
    },
    SettingSpec {
        id: SettingId::RawVolumetricsRaymarchQuality,
        label: "Qualité ray-march volumétrique",
        when: When::Reset,
        control: Control::Choice,
        options: &["Défaut du jeu", "Bas", "Moyen", "Élevé", "Ultra"],
        default: 0,
    },
    SettingSpec {
        id: SettingId::RawVolumetricsRaymarchResolutionUnclamped,
        label: "Volumétrique pleine résolution",
        when: When::Reset,
        control: Control::Choice,
        options: &["Défaut du jeu", "Désactivé", "Activé"],
        default: 0,
    },
    SettingSpec {
        id: SettingId::RawWaterLightingQuality,
        label: "Qualité éclairage de l'eau",
        when: When::Reset,
        control: Control::Choice,
        options: &["Défaut du jeu", "Bas", "Moyen", "Élevé", "Ultra"],
        default: 0,
    },
    SettingSpec {
        id: SettingId::RawWaterReflectionResX,
        label: "Largeur reflets de l'eau",
        when: When::Reset,
        control: Control::Choice,
        options: &["Défaut du jeu", "256", "512", "1024", "2048"],
        default: 0,
    },
    SettingSpec {
        id: SettingId::RawWaterReflectionResY,
        label: "Hauteur reflets de l'eau",
        when: When::Reset,
        control: Control::Choice,
        options: &["Défaut du jeu", "128", "256", "512", "1024"],
        default: 0,
    },
    SettingSpec {
        id: SettingId::RawWaterReflectionSsr,
        label: "Reflets écran de l'eau",
        when: When::Now,
        control: Control::Choice,
        options: &["Défaut du jeu", "Désactivé", "Activé"],
        default: 0,
    },
    SettingSpec {
        id: SettingId::RawWaterSimulationQuality,
        label: "Qualité simulation de l'eau",
        when: When::Reset,
        control: Control::Choice,
        options: &["Défaut du jeu", "Bas", "Moyen", "Élevé", "Ultra"],
        default: 0,
    },
    SettingSpec {
        id: SettingId::RawWaterSurfaceWaveSimQuality,
        label: "Simulation des vagues",
        when: When::Reset,
        control: Control::Choice,
        options: &["Défaut du jeu", "Bas", "Moyen", "Élevé", "Ultra"],
        default: 0,
    },
    SettingSpec {
        id: SettingId::RawWaterTessellationQuality,
        label: "Tessellation de l'eau",
        when: When::Start,
        control: Control::Choice,
        options: &["Défaut du jeu", "Bas", "Moyen", "Élevé", "Ultra"],
        default: 0,
    },
    SettingSpec {
        id: SettingId::RawWeaponMaxTextureQuality,
        label: "Limite textures armes",
        when: When::Now,
        control: Control::Choice,
        options: &["Défaut du jeu", "Bas", "Moyen", "Élevé", "Ultra"],
        default: 0,
    },
    SettingSpec {
        id: SettingId::RawWorldHeightShadowQuality,
        label: "Qualité ombres carte de hauteur",
        when: When::Now,
        control: Control::Choice,
        options: &["Défaut du jeu", "0", "1", "2", "3"],
        default: 0,
    },
    SettingSpec {
        id: SettingId::RawMapMsaa,
        label: "Multi-échantillonnage carte",
        when: When::Start,
        control: Control::Choice,
        options: &["Défaut du jeu", "Désactivé", "Activé"],
        default: 0,
    },
    SettingSpec {
        id: SettingId::RawVrsEnabled,
        label: "Ombrage à taux variable (VRS)",
        when: When::Start,
        control: Control::Choice,
        options: &["Défaut du jeu", "Désactivé", "Activé"],
        default: 0,
    },
    SettingSpec {
        id: SettingId::RawTimecycleQuality,
        label: "Qualité du cycle jour/nuit",
        when: When::Now,
        control: Control::Choice,
        options: &["Défaut du jeu", "Bas", "Moyen", "Élevé", "Ultra"],
        default: 0,
    },
    SettingSpec {
        id: SettingId::RawManualMipBias,
        label: "Biais de niveau de texture",
        when: When::Now,
        control: Control::Choice,
        options: &["Défaut du jeu", "-2", "-1", "-0.5", "0", "0.5", "1"],
        default: 0,
    },
    game_row!(HdrExposure, Slider, "Exposition HDR"),
    game_row!(HdrHighlights, Slider, "Hautes lumières HDR"),
    game_row!(HdrShadows, Slider, "Ombres HDR"),
    game_row!(HdrContrast, Slider, "Contraste HDR"),
    game_row!(HdrSaturation, Slider, "Saturation HDR"),
    game_row!(HdrHighlightSaturation, Slider, "Saturation hautes lumières HDR"),
    game_row!(HdrBlowout, Slider, "Blanchiment hautes lumières HDR"),
    game_row!(HdrBlackFloor, Slider, "Niveau de noir HDR"),
    game_row!(HdrVignette, Slider, "Vignettage HDR"),
    game_row!(HdrDither, Slider, "Tramage HDR"),
    game_row!(HdrHueCorrection, Slider, "Correction de teinte HDR"),
    game_row!(HdrGradeStrength, Slider, "Force de l'étalonnage HDR"),
    game_row!(HdrWhiteClip, Slider, "Écrêtage du blanc HDR"),
    game_row!(HdrGammaCorrection, Choice, "Correction gamma HDR"),
    game_row!(HdrHueProcessor, Choice, "Processeur de teinte HDR"),
    game_row!(HdrPerChannel, Choice, "Mappage tonal HDR par canal"),
    game_row!(HdrBlowoutRestoration, Slider, "Restauration blanchiment HDR"),
    game_row!(HdrSaturationCorrection, Slider, "Correction saturation HDR"),
    game_row!(HdrGradeHueCorrection, Slider, "Teinte de l'étalonnage HDR"),
    game_row!(HdrRenodxUpgrade, Choice, "Étalonnage HDR (RenoDX)"),
    SettingSpec {
        id: SettingId::MotionBlurScale,
        label: "Force du flou de mouvement",
        when: When::Now,
        control: Control::Choice,
        options: &["25%", "50%", "75%", "100%", "150%", "200%"],
        default: 3,
    },
];

/// Returns `Some(reason)` when a row does not apply to the currently active upscaler
/// (e.g. normal DLSS-only controls under DLSS RR, or `RrMode` when DLSS RR is off).
fn rr_active(settings: &Settings) -> bool {
    let upscaler = settings.known(SettingId::Upscaler);
    upscaler == Some(value::UPSCALER_DLSS_RR)
        || (upscaler == Some(value::UPSCALER_DLSS)
            && settings.known(SettingId::RayReconstruction) == Some(value::ON))
}

pub fn rr_controls(settings: &Settings, id: SettingId) -> bool {
    rr_active(settings) && match id {
        SettingId::DlssPreset => true,
        SettingId::UpscaleQuality => settings.known(SettingId::RrMode).is_some_and(|m| m != 0),
        _ => false,
    }
}

pub fn row_disabled_reason(settings: &Settings, id: SettingId) -> Option<&'static str> {
    let upscaler = settings.known(SettingId::Upscaler);
    match id {
        SettingId::RrMode if !rr_active(settings) => Some("Nécessite DLSS RR"),
        SettingId::DlssPreset if rr_controls(settings, id)
            || upscaler.is_some_and(|u| u != value::UPSCALER_DLSS) => Some("DLSS uniquement"),
        SettingId::UpscaleQuality if rr_controls(settings, id) => Some("Mode RR actif"),
        SettingId::FrameGen
            if upscaler == Some(value::UPSCALER_OFF)
                && settings.known(SettingId::FrameGen).is_none_or(|fg| fg == value::FG_OFF) =>
        {
            Some("Nécessite un upscaler")
        }
        _ => None,
    }
}

/// Settings as a set, one bit each.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct IdSet([u64; SETTING_COUNT.div_ceil(64)]);

impl IdSet {
    pub fn contains(&self, id: SettingId) -> bool {
        self.0[id.index() / 64] & (1 << (id.index() % 64)) != 0
    }

    pub fn insert(&mut self, id: SettingId) {
        self.0[id.index() / 64] |= 1 << (id.index() % 64);
    }

    pub fn remove(&mut self, id: SettingId) {
        self.0[id.index() / 64] &= !(1 << (id.index() % 64));
    }

    pub fn is_empty(&self) -> bool {
        self.0.iter().all(|&w| w == 0)
    }

    pub fn len(&self) -> u32 {
        self.0.iter().map(|w| w.count_ones()).sum()
    }

    pub fn iter(self) -> impl Iterator<Item = SettingId> {
        SettingId::ALL.into_iter().filter(move |&id| self.contains(id))
    }

    pub fn words(&self) -> &[u64] {
        &self.0
    }
}

impl FromIterator<SettingId> for IdSet {
    fn from_iter<I: IntoIterator<Item = SettingId>>(ids: I) -> Self {
        let mut set = Self::default();
        ids.into_iter().for_each(|id| set.insert(id));
        set
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Settings {
    values: [u16; SETTING_COUNT],
    unknown: IdSet,
}

impl Default for Settings {
    fn default() -> Self {
        Self::defaults()
    }
}

impl Settings {
    pub fn defaults() -> Self {
        Self {
            values: CATALOG.map(|s| s.default),
            unknown: IdSet::default(),
        }
    }

    pub fn get(&self, id: SettingId) -> u16 {
        self.values[id.index()]
    }

    /// The value the host is known to hold, or `None` when it holds a choice this menu cannot show.
    pub fn known(&self, id: SettingId) -> Option<u16> {
        self.is_known(id).then(|| self.get(id))
    }

    pub fn is_known(&self, id: SettingId) -> bool {
        !self.unknown.contains(id)
    }

    /// Marks the host's value as a choice outside this menu's options, so it is shown and kept as is.
    pub fn with_unknown(mut self, id: SettingId) -> Self {
        self.values[id.index()] = 0;
        self.unknown.insert(id);
        self
    }

    pub fn is_on(&self, id: SettingId) -> bool {
        self.get(id) != value::OFF
    }

    pub fn set(&mut self, id: SettingId, v: u16) -> bool {
        let max = id.spec().options.len() as u16 - 1;
        let v = v.min(max);
        let changed = self.values[id.index()] != v || !self.is_known(id);
        self.values[id.index()] = v;
        self.unknown.remove(id);
        changed
    }

    pub fn with(mut self, id: SettingId, v: u16) -> Self {
        self.set(id, v);
        self
    }

    pub fn label(&self, id: SettingId) -> &'static str {
        if !self.is_known(id) {
            return CUSTOM;
        }
        match id.spec().options[usize::from(self.get(id))] {
            "" => DEFAULT_LABEL,
            text => text,
        }
    }

    pub fn stepped(&self, id: SettingId, delta: i32, wrap: bool) -> u16 {
        let n = id.spec().options.len() as i32;
        if !self.is_known(id) {
            return if delta > 0 { 0 } else { (n - 1) as u16 };
        }
        let v = self.get(id) as i32 + delta;
        if wrap {
            v.rem_euclid(n) as u16
        } else {
            v.clamp(0, n - 1) as u16
        }
    }
}

/// The most rows one category lists: they all show at once, nothing scrolls.
pub const MAX_ROWS: usize = 7;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rows {
    ids: [SettingId; MAX_ROWS],
    len: usize,
}

impl Rows {
    /// The rows a category lists; the HDR ones only while HDR is on.
    pub fn for_tab(tab: Tab, settings: &Settings) -> Self {
        let mut ids = [SettingId::Upscaler; MAX_ROWS];
        let mut len = 0;
        let hdr = settings.is_on(SettingId::Hdr);
        for row in PANEL.iter().filter(|r| r.tab == tab) {
            if !hdr && matches!(row.id, SettingId::HdrPeak | SettingId::HdrPaperWhite) {
                continue;
            }
            ids[len] = row.id;
            len += 1;
        }
        Self { ids, len }
    }

    pub fn as_slice(&self) -> &[SettingId] {
        &self.ids[..self.len]
    }

    pub fn len(&self) -> usize {
        self.len
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn every_experimental_ray_tracing_switch_starts_off() {
        for (id, key, when) in [
            (SettingId::StandaloneRtao, "standalone_rtao", When::Reset),
            (SettingId::RtDistantFull, "rt_distant_full", When::Now),
        ] {
            assert!(id.panel_row().is_none());
            let spec = id.spec();
            assert_eq!((spec.id, spec.control, spec.when), (id, Control::Toggle, when));
            assert_eq!(spec.options[spec.default as usize], "Désactivé");
            let canon = id.canon().unwrap();
            assert_eq!((canon.section, canon.key, canon.tokens), ("graphics", key, &["off", "on"][..]));
        }
    }

    #[test]
    fn no_setting_offers_standalone_path_traced_gi() {
        let gi = |id: &SettingId| {
            let label = id.spec().label.to_lowercase().replace('-', " ");
            label.contains("gi path tracing") || id.canon().is_some_and(|canon| canon.key == "pt_gi_only")
        };
        assert_eq!(SettingId::ALL.iter().find(|id| gi(id)), None);
    }

    #[test]
    fn path_tracing_starts_off_and_is_left_to_the_launcher() {
        assert!(SettingId::PathTracing.panel_row().is_none());
        let spec = &CATALOG[SettingId::PathTracing.index()];
        assert_eq!((spec.options[spec.default as usize], spec.when), ("Désactivé", When::Reset));
    }

    use super::*;

    #[test]
    fn catalog_is_indexed_by_id() {
        for (i, s) in CATALOG.iter().enumerate() {
            assert_eq!(s.id.index(), i);
            assert_eq!(SettingId::ALL[i], s.id);
            assert!((s.default as usize) < s.options.len());
            if s.control == Control::Toggle {
                assert_eq!(s.options, OFF_ON);
            }
        }
    }

    #[test]
    fn every_category_is_short_and_lists_each_setting_once() {
        let hdr = Settings::defaults().with(SettingId::Hdr, value::ON);
        for tab in Tab::ALL {
            let n = Rows::for_tab(tab, &hdr).len();
            // The achievements tab draws its own rows.
            assert_eq!(n == 0, tab == Tab::Achievements, "{tab:?}");
            assert!(n <= MAX_ROWS, "{tab:?}: {n}");
        }
        assert!(Rows::for_tab(Tab::General, &hdr).len() + 2 <= MAX_ROWS, "its two buttons fit too");
        assert_eq!(IdSet::from_iter(PANEL.iter().map(|r| r.id)).len() as usize, PANEL.len());
        for row in PANEL {
            let label = row.id.spec().label;
            assert!(row.help.ends_with('.') && !row.help.starts_with(label), "{label}: {}", row.help);
            assert!(!row.help.contains("LARP_"), "{label}: {}", row.help);
        }
        assert_eq!(Tab::ALL.map(Tab::label), ["Image", "Fluidité", "Effets", "Écran", "Commandes", "Général", "Succès"]);
        assert!(SettingId::DlssNr.panel_row().is_none());
        assert!(SettingId::OverlayStyle.panel_row().is_none());
    }

    #[test]
    fn the_hdr_brightness_shows_only_while_hdr_is_on() {
        let off = Settings::defaults().with(SettingId::Hdr, value::OFF);
        let on = off.with(SettingId::Hdr, value::ON);
        for id in [SettingId::HdrPeak, SettingId::HdrPaperWhite] {
            assert!(!Rows::for_tab(Tab::Screen, &off).as_slice().contains(&id), "{id:?}");
            assert!(Rows::for_tab(Tab::Screen, &on).as_slice().contains(&id), "{id:?}");
        }
    }

    #[test]
    fn the_new_live_rows_carry_their_choices_and_timing() {
        assert_eq!(SettingId::TextureDetail.spec().options, &["Complet", "1 niveau en moins", "2 niveaux en moins"]);
        assert_eq!(SettingId::TextureDetail.spec().when, When::Now);
        assert_eq!(SettingId::MotionBlur.spec().when, When::Reset);
        assert_eq!(SettingId::MotionBlur.spec().control, Control::Choice);
        assert_eq!(SettingId::RrMode.spec().options.len(), 6);
        assert_eq!(SettingId::Refresh.spec().when, When::Now);
        assert_eq!(SettingId::Reflex.spec().when, When::Now);
        assert_eq!(SettingId::UpscaleQuality.spec().when, When::Reset);
    }

    #[test]
    fn streamline_frame_gen_backend_shows_the_skodar_label() {
        let id = SettingId::StreamlineFg;
        let settings = Settings::defaults().with(id, value::FG_BACKEND_STREAMLINE);
        assert_eq!(settings.label(id), "Streamline (Skodar)");
        let mvfg = id
            .canon()
            .unwrap()
            .tokens
            .iter()
            .position(|token| *token == "mvfg")
            .unwrap();
        let settings = settings.with(id, mvfg as u16);
        assert_eq!(settings.label(id), "MVFG");
    }

    #[test]
    fn set_clamps_and_steps_wrap_or_stop() {
        let mut s = Settings::defaults();
        assert!(s.set(SettingId::FrameGen, 9));
        assert_eq!(s.get(SettingId::FrameGen), value::FG_6X);
        assert_eq!(s.stepped(SettingId::FrameGen, 1, true), value::FG_OFF);
        assert_eq!(s.stepped(SettingId::FrameGen, 1, false), value::FG_6X);
        assert!(!s.set(SettingId::FrameGen, value::FG_6X));
    }

    #[test]
    fn frame_generation_steps_live_from_2x_to_4x_and_up_to_6x() {
        let mut s = Settings::defaults().with(SettingId::FrameGen, value::FG_2X);
        assert_eq!(s.label(SettingId::FrameGen), "2×");
        let to = s.stepped(SettingId::FrameGen, 2, false);
        assert_eq!(to, value::FG_4X);
        assert!(s.set(SettingId::FrameGen, to));
        assert_eq!(s.label(SettingId::FrameGen), "4×");
        assert_eq!(s.stepped(SettingId::FrameGen, 9, false), value::FG_6X);
        assert_eq!(SettingId::FrameGen.spec().options, &["Désactivé", "2×", "3×", "4×", "5×", "6×"]);
    }

    #[test]
    fn an_id_set_holds_every_setting_on_its_own() {
        let mut all = IdSet::default();
        for id in SettingId::ALL {
            assert!(!all.contains(id));
            all.insert(id);
        }
        assert_eq!(all.len() as usize, SETTING_COUNT);
        assert!(all.iter().eq(SettingId::ALL));
        let last = SettingId::ALL[SETTING_COUNT - 1];
        all.remove(last);
        assert!(!all.contains(last) && all.contains(SettingId::ALL[0]));
        assert_eq!(SettingId::ALL.into_iter().collect::<IdSet>().len() as usize, SETTING_COUNT);
        assert!(IdSet::default().is_empty());
    }

    #[test]
    fn an_unknown_host_value_reads_custom_and_any_edit_replaces_it() {
        let s = Settings::defaults().with_unknown(SettingId::Refresh);
        assert_eq!(s.label(SettingId::Refresh), CUSTOM);
        assert_eq!(s.known(SettingId::Refresh), None);
        assert_eq!(s.stepped(SettingId::Refresh, 1, false), 0);
        assert_eq!(s.stepped(SettingId::Refresh, -1, false), value::FPS_240);
        let mut edited = s;
        assert!(edited.set(SettingId::Refresh, s.get(SettingId::Refresh)));
        assert_eq!(edited.known(SettingId::Refresh), Some(value::FPS_UNLIMITED));
        assert_eq!(edited.label(SettingId::Refresh), "Illimité");
        assert_ne!(s, edited);
    }

    #[test]
    fn defaults_match_what_the_game_runs_with_nothing_saved() {
        let s = Settings::defaults();
        assert_eq!(s.label(SettingId::FrameGen), "Désactivé");
        assert_eq!(s.label(SettingId::UpscaleQuality), "Qualité");
        assert_eq!(SettingId::Upscaler.spec().options[3], "Désactivé");
        assert_eq!(s.get(SettingId::PadChord), value::ON, "Start and Select open the quick panel");
        assert_eq!(s.label(SettingId::PadFirstPerson), "Désactivé");
        assert_eq!(s.label(SettingId::WindowMode), "Fenêtre sans bordure");
        assert_eq!(s.label(SettingId::HdrBrightness), "1.00");
        assert_eq!(s.label(SettingId::SharpenMode), "FidelityFX CAS");
        assert_eq!(s.label(SettingId::PerfOverlayStyle), "Moderne");
        assert_eq!(s.label(SettingId::OverlayStyle), "Moderne (v0.8)");
        assert_eq!(s.label(SettingId::PerfCorner), "Haut droite");
        assert_eq!(s.get(SettingId::ShaderToast), value::ON);
        assert_eq!((s.get(SettingId::DsTriggers), s.get(SettingId::DsHaptics), s.get(SettingId::AimVignette)), (value::ON, value::ON, value::ON));
        assert_eq!((s.get(SettingId::WeatherFix), s.get(SettingId::RainFix)), (value::ON, value::ON));
    }

    #[test]
    fn pc_port_rows_are_honest_about_when_they_apply() {
        for (id, when) in [
            (SettingId::WindowMode, When::Now),
            (SettingId::HdrBrightness, When::Now),
            (SettingId::SharpenMode, When::Now),
            (SettingId::PadFirstPerson, When::Now),
            (SettingId::DsTriggers, When::Now),
            (SettingId::DsHaptics, When::Now),
            (SettingId::DsPs5Feel, When::Start),
            (SettingId::Vignette, When::Now),
            (SettingId::AimVignette, When::Start),
            (SettingId::WeatherFix, When::Start),
            (SettingId::RainFix, When::Now),
            (SettingId::FirstPersonFov, When::Now),
        ] {
            assert_eq!(id.spec().when, when, "{id:?}");
        }
        let brightness = SettingId::HdrBrightness.spec();
        assert_eq!(brightness.control, Control::Slider);
        assert_eq!((brightness.options.len(), brightness.options[0], brightness.options[30]), (35, "0.50", "2.00"));
        let fov = SettingId::FirstPersonFov.spec();
        assert_eq!((fov.control, fov.default), (Control::Slider, value::OFF));
        assert!(fov.label.contains("Expérimental"));
        assert_eq!((fov.options.len(), fov.options[0], fov.options[1], fov.options[61]), (62, "Désactivé", "60°", "120°"));
        assert_eq!(Settings::defaults().label(SettingId::FirstPersonFov), "Désactivé");
    }

    #[test]
    fn the_controller_chord_is_a_live_controls_toggle() {
        let spec = SettingId::PadChord.spec();
        assert_eq!(spec.label, "Ouvrir à la manette");
        assert_eq!((spec.when, spec.control), (When::Now, Control::Toggle));
        let row = SettingId::PadChord.panel_row().unwrap();
        assert_eq!(row.tab, Tab::General);
        assert!(row.help.contains("Start et Select"));
    }

    #[test]
    fn no_row_promises_an_instant_apply_for_reset_or_start() {
        assert_eq!(SettingId::StreamlineFg.spec().when, When::Start);
        assert_eq!(SettingId::RtQuality.spec().when, When::Reset);
        assert_eq!(SettingId::PathTracing.spec().when, When::Reset);
        assert_eq!(SettingId::FrameWarp.spec().when, When::Start);
        assert_eq!(SettingId::DlssNr.spec().when, When::Start);
    }

    #[test]
    fn frame_gen_shows_needs_upscaler_when_upscaler_is_off_but_allows_turning_off() {
        let mut s = Settings::defaults()
            .with(SettingId::Upscaler, value::UPSCALER_OFF)
            .with(SettingId::FrameGen, value::FG_OFF);
        assert_eq!(row_disabled_reason(&s, SettingId::FrameGen), Some("Nécessite un upscaler"));

        // If FrameGen was already non-Off in saved config, still allow turning it Off.
        s.set(SettingId::FrameGen, value::FG_2X);
        assert_eq!(row_disabled_reason(&s, SettingId::FrameGen), None);

        // With an active upscaler (DLSS), FrameGen is enabled.
        s.set(SettingId::Upscaler, value::UPSCALER_DLSS);
        s.set(SettingId::FrameGen, value::FG_OFF);
        assert_eq!(row_disabled_reason(&s, SettingId::FrameGen), None);
    }

    #[test]
    fn fg_camera_defaults_to_real() {
        assert_eq!(Settings::defaults().get(SettingId::FgCamera), value::FG_CAMERA_REAL);
    }

}
