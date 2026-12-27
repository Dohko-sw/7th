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

impl When {
    pub fn badge(self) -> &'static str {
        match self {
            When::Now => "En direct",
            When::Reset => "Réinitialise l'image",
            When::Start => "Redémarrage requis",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Tab {
    Graphics,
    DisplayHdr,
    Controls,
    OverlayHud,
    Experimental,
    Achievements,
}

impl Tab {
    pub const ALL: [Tab; 6] = [
        Tab::Graphics,
        Tab::DisplayHdr,
        Tab::Controls,
        Tab::OverlayHud,
        Tab::Experimental,
        Tab::Achievements,
    ];

    /// The tabs offered while the achievements tab is hidden.
    pub const WITHOUT_ACHIEVEMENTS: [Tab; 5] = [
        Tab::Graphics,
        Tab::DisplayHdr,
        Tab::Controls,
        Tab::OverlayHud,
        Tab::Experimental,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Tab::Graphics => "Graphismes",
            Tab::DisplayHdr => "Affichage et HDR",
            Tab::Controls => "Commandes",
            Tab::OverlayHud => "Overlay et HUD",
            Tab::Experimental => "Expérimental",
            Tab::Achievements => "Succès",
        }
    }

    pub(crate) fn short_label(self) -> &'static str {
        match self {
            Tab::Graphics => "Graphismes",
            Tab::DisplayHdr => "Affichage",
            Tab::Controls => "Commandes",
            Tab::OverlayHud => "Overlay",
            Tab::Experimental => "Labo",
            Tab::Achievements => "Succès",
        }
    }

    pub(crate) fn shown(achievements_enabled: bool) -> &'static [Tab] {
        if achievements_enabled { &Tab::ALL } else { &Tab::WITHOUT_ACHIEVEMENTS }
    }

    pub fn index(self) -> usize {
        self as usize
    }

    pub fn step(self, delta: i32) -> Tab {
        let n = Tab::ALL.len() as i32;
        Tab::ALL[(self.index() as i32 + delta).rem_euclid(n) as usize]
    }
}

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

    pub fn listed(self) -> bool {
        !UNLISTED.contains(&self)
    }

    /// True for a field of the game's settings block offered by Raw Engine Tweaks.
    pub fn is_raw(self) -> bool {
        self.canon().is_some_and(|canon| canon.section == "raw_block")
    }
}

pub const UNLISTED: [SettingId; 1] = [SettingId::DlssNr];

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
    pub home: Tab,
    pub advanced: bool,
    pub when: When,
    pub control: Control,
    pub options: &'static [&'static str],
    pub default: u16,
    pub blurb: [&'static str; 2],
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
    ($id:ident, $home:ident, $control:ident, $label:literal, $first:literal, $second:literal) => {
        SettingSpec {
            id: SettingId::$id,
            label: $label,
            home: Tab::$home,
            advanced: true,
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
            blurb: [$first, $second],
        }
    };
}

pub const CATALOG: [SettingSpec; SETTING_COUNT] = [
    SettingSpec {
        id: SettingId::Upscaler,
        label: "Upscaler",
        home: Tab::Graphics,
        advanced: false,
        when: When::Reset,
        control: Control::Choice,
        options: &["DLSS", "FSR", "XeSS", "Désactivé", "DLSS RR", "DittoSR"],
        default: 0,
        blurb: [
            "Dessine moins de pixels, puis reconstruit une image nette.",
            "Désactivé garde le scaler du jeu, DLSS convient à NVIDIA.",
        ],
    },
    SettingSpec {
        id: SettingId::UpscaleQuality,
        label: "Qualité d'upscaling",
        home: Tab::Graphics,
        advanced: false,
        when: When::Reset,
        control: Control::Choice,
        options: &["Performance", "Équilibré", "Qualité", "Ultra qualité", "DLAA", "Ultra performance"],
        default: 2,
        blurb: [
            "À quel point le jeu est rendu sous la résolution de l'écran.",
            "Performance donne le plus d'images, DLAA garde chaque pixel.",
        ],
    },
    SettingSpec {
        id: SettingId::DlssPreset,
        label: "Préréglage DLSS",
        home: Tab::Graphics,
        advanced: true,
        when: When::Reset,
        control: Control::Choice,
        options: &["Auto", "Préréglage J", "Préréglage K", "Préréglage L", "Préréglage M"],
        default: 0,
        blurb: [
            "Choisit le modèle d'image NVIDIA qui nettoie le rendu.",
            "Auto choisit un préréglage selon le mode de qualité DLSS.",
        ],
    },
    SettingSpec {
        id: SettingId::RayReconstruction,
        label: "Ray Reconstruction",
        home: Tab::Graphics,
        advanced: false,
        when: When::Reset,
        control: Control::Toggle,
        options: OFF_ON,
        default: 0,
        blurb: [
            "L'IA NVIDIA nettoie la lumière et les reflets en ray tracing.",
            "Nécessite DLSS comme upscaler.",
        ],
    },
    SettingSpec {
        id: SettingId::RtQuality,
        label: "Qualité du ray tracing",
        home: Tab::Graphics,
        advanced: false,
        when: When::Reset,
        control: Control::Choice,
        options: &["Par défaut (origine)", "Net", "Max", "Auto", "Brut", "RR"],
        default: 0,
        blurb: [
            "Affine le nettoyage de l'éclairage ray tracing à chaque image.",
            "Par défaut garde le rendu d'origine, Net et Max sont plus nets.",
        ],
    },
    SettingSpec {
        id: SettingId::PathTracing,
        label: "Path tracing",
        home: Tab::Experimental,
        advanced: false,
        when: When::Reset,
        control: Control::Choice,
        options: &["Désactivé", "Allégé", "Complet"],
        default: 0,
        blurb: [
            "Expérimental : lumière indirecte, ombres du soleil en Complet.",
            "Prochaine réinitialisation d'image, avec DLSS RR et GI Ultra.",
        ],
    },
    SettingSpec {
        id: SettingId::StandaloneRtao,
        label: "RTAO autonome",
        home: Tab::Experimental,
        advanced: false,
        when: When::Reset,
        control: Control::Toggle,
        options: OFF_ON,
        default: 0,
        blurb: [
            "Expérimental : ombrage de contact ray tracing sans path tracing.",
            "Avec DLSS, DLAA, FSR et XeSS, le path tracing le remplace.",
        ],
    },
    SettingSpec {
        id: SettingId::RtDistantFull,
        label: "Ombres RT lointaines pleine résolution",
        home: Tab::Experimental,
        advanced: false,
        when: When::Now,
        control: Control::Toggle,
        options: OFF_ON,
        default: 0,
        blurb: [
            "Expérimental : trace les ombres RT lointaines à chaque pixel.",
            "Les changements s'appliquent immédiatement.",
        ],
    },
    game_row!(
        RrPreset,
        Graphics,
        Choice,
        "Préréglage Ray Reconstruction",
        "Choisit le modèle DLSS Ray Reconstruction.",
        "Par défaut suit le préréglage du moteur."
    ),
    SettingSpec {
        id: SettingId::RrMode,
        label: "Mode Ray Reconstruction",
        home: Tab::Graphics,
        advanced: true,
        when: When::Reset,
        control: Control::Choice,
        options: &["Auto", "DLAA", "Qualité", "Équilibré", "Performance", "Ultra performance"],
        default: 0,
        blurb: [
            "Netteté de l'image quand Ray Reconstruction est actif.",
            "Auto suit la qualité d'upscaling.",
        ],
    },
    SettingSpec {
        id: SettingId::FrameGen,
        label: "Génération d'images",
        home: Tab::Graphics,
        advanced: false,
        when: When::Reset,
        control: Control::Choice,
        options: &["Désactivé", "2×", "3×", "4×", "5×", "6×"],
        default: 0,
        blurb: [
            "Insère des images entre les vraies pour fluidifier le mouvement.",
            "Ajoute un peu de latence, idéal au-dessus de 60 FPS.",
        ],
    },
    SettingSpec {
        id: SettingId::StreamlineFg,
        label: "Moteur de génération d'images",
        home: Tab::Graphics,
        advanced: false,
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
        blurb: [
            "Auto choisit un moteur selon l'upscaler et le matériel.",
            "Même fournisseur : réinitialisation. Sinon : redémarrage.",
        ],
    },
    SettingSpec {
        id: SettingId::FgCamera,
        label: "Mode caméra FG",
        home: Tab::Graphics,
        advanced: false,
        when: When::Now,
        control: Control::Choice,
        options: &["Projection", "Réelle (par défaut)"],
        default: 1,
        blurb: ["", ""],
    },
    SettingSpec {
        id: SettingId::Reflex,
        label: "NVIDIA Reflex",
        home: Tab::Graphics,
        advanced: false,
        when: When::Now,
        control: Control::Choice,
        options: &["Désactivé", "Activé", "Activé + Boost", "Frame Warp"],
        default: 1,
        blurb: [
            "Réduit le délai entre l'appui sur une touche et son effet.",
            "Boost va un peu plus loin au prix d'un peu plus d'énergie.",
        ],
    },
    SettingSpec {
        id: SettingId::Refresh,
        label: "Limite d'images par seconde",
        home: Tab::DisplayHdr,
        advanced: false,
        when: When::Now,
        control: Control::Choice,
        options: &["Illimité", "30 FPS", "40 FPS", "60 FPS", "120 FPS", "240 FPS"],
        default: 0,
        blurb: [
            "Plafonne le nombre d'images dessinées par seconde.",
            "Un plafond stabilise le mouvement et calme les ventilateurs.",
        ],
    },
    SettingSpec {
        id: SettingId::Hdr,
        label: "Sortie HDR",
        home: Tab::DisplayHdr,
        advanced: false,
        when: When::Start,
        control: Control::Toggle,
        options: OFF_ON,
        default: 0,
        blurb: [
            "Hautes lumières plus vives et couleurs riches sur écran HDR.",
            "À activer seulement si votre écran prend en charge le HDR.",
        ],
    },
    game_row!(
        Exposure,
        DisplayHdr,
        Slider,
        "Exposition (EV)",
        "Éclaircit ou assombrit l'image finale.",
        "Zéro garde la luminosité d'origine."
    ),
    SettingSpec {
        id: SettingId::HdrPeak,
        label: "Luminosité max HDR",
        home: Tab::DisplayHdr,
        advanced: false,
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
        blurb: [
            "Indique au jeu la luminosité maximale de votre écran.",
            "Réglez selon l'écran : ni écrêtage ni hautes lumières ternes.",
        ],
    },
    SettingSpec {
        id: SettingId::Sharpening,
        label: "Netteté",
        home: Tab::Graphics,
        advanced: false,
        when: When::Now,
        control: Control::Slider,
        options: &["Désactivé", "0.1", "0.2", "0.3", "0.4", "0.5", "0.6", "0.7", "0.8", "0.9", "1.0"],
        default: 0,
        blurb: [
            "Rend l'image upscalée plus nette.",
            "Trop forte, elle durcit les contours.",
        ],
    },
    SettingSpec {
        id: SettingId::TextureDetail,
        label: "Détail des textures",
        home: Tab::Graphics,
        advanced: false,
        when: When::Now,
        control: Control::Choice,
        options: &["Complet", "1 niveau en moins", "2 niveaux en moins"],
        default: 0,
        blurb: [
            "Moins de détail libère la VRAM et stabilise la fluidité.",
            "Complet garde le détail de texture maximal.",
        ],
    },
    SettingSpec {
        id: SettingId::MotionBlur,
        label: "Flou de mouvement",
        home: Tab::Graphics,
        advanced: false,
        when: When::Reset,
        control: Control::Choice,
        options: &["Désactivé", "25%", "50%", "75%", "100%", "150%", "200%"],
        default: 4,
        blurb: [
            "Règle le flou des mouvements rapides.",
            "100% est l'intensité standard du jeu.",
        ],
    },
    game_row!(
        HudPlacement,
        OverlayHud,
        Choice,
        "Position du HUD",
        "Déplace le radar vers les bords d'un écran ultra-large.",
        "Centré garde la position d'origine."
    ),
    game_row!(
        HudScale,
        OverlayHud,
        Slider,
        "Échelle du HUD",
        "Change la taille du radar en bas à gauche.",
        "100% garde sa taille d'origine."
    ),
    game_row!(
        Language,
        OverlayHud,
        Choice,
        "Langue",
        "Définit la langue du menu et du HUD de performance.",
        "Par défaut suit la langue du système."
    ),
    SettingSpec {
        id: SettingId::PerfHud,
        label: "Overlay de performance",
        home: Tab::OverlayHud,
        advanced: false,
        when: When::Now,
        control: Control::Choice,
        options: &["Désactivé", "Compact", "Détaillé"],
        default: value::HUD_COMPACT,
        blurb: [
            "Affiche la fluidité et le temps d'image pendant le jeu.",
            "Appuyez sur F9 pour en changer à tout moment.",
        ],
    },
    SettingSpec {
        id: SettingId::OpenBindings,
        label: OPEN_BINDINGS_LABEL,
        home: Tab::Controls,
        advanced: false,
        when: When::Now,
        control: Control::Button,
        options: &[""],
        default: 0,
        blurb: [
            "Lie chaque action à une touche du clavier ou de la souris.",
            "Entrée ou un clic ouvre le panneau des touches.",
        ],
    },
    SettingSpec {
        id: SettingId::Prompts,
        label: "Icônes des boutons",
        home: Tab::Controls,
        advanced: false,
        when: When::Now,
        control: Control::Choice,
        options: &["Auto", "Xbox", "PlayStation", "Clavier", "Steam"],
        default: 0,
        blurb: [
            "Choisit les icônes de boutons affichées par le jeu.",
            "Auto suit la dernière manette ou le clavier utilisé.",
        ],
    },
    SettingSpec {
        id: SettingId::ReduceMotion,
        label: "Réduire les animations",
        home: Tab::OverlayHud,
        advanced: false,
        when: When::Now,
        control: Control::Toggle,
        options: OFF_ON,
        default: 0,
        blurb: [
            "Désactive les glissements et fondus de ce menu.",
            "Les changements s'appliquent immédiatement.",
        ],
    },
    SettingSpec {
        id: SettingId::BootHint,
        label: "Rappel au démarrage",
        home: Tab::OverlayHud,
        advanced: true,
        when: When::Now,
        control: Control::Toggle,
        options: OFF_ON,
        default: 1,
        blurb: [
            "Affiche un bref rappel des touches du menu au lancement du jeu.",
            "Il disparaît de lui-même après quelques secondes.",
        ],
    },
    SettingSpec {
        id: SettingId::PadChord,
        label: "Combinaison manette du menu",
        home: Tab::OverlayHud,
        advanced: false,
        when: When::Now,
        control: Control::Toggle,
        options: OFF_ON,
        default: 1,
        blurb: [
            "Désactivé : Start/Select agissent de suite, F10 ouvre le menu.",
            "Activé : Start+Select l'ouvre aussi, après un court délai.",
        ],
    },
    SettingSpec {
        id: SettingId::FrameWarp,
        label: "Reflex 2 Frame Warp (Exp.)",
        home: Tab::Graphics,
        advanced: true,
        when: When::Start,
        control: Control::Toggle,
        options: OFF_ON,
        default: 0,
        blurb: [
            "Expérimental : recale la vue sur l'entrée avant l'affichage.",
            "Présenteur natif (sans FG Streamline/XeSS). Redémarrage requis.",
        ],
    },
    SettingSpec {
        id: SettingId::DlssNr,
        label: "DLSS 5 Rendu neuronal (Exp.)",
        home: Tab::Experimental,
        advanced: true,
        when: When::Start,
        control: Control::Toggle,
        options: OFF_ON,
        default: 0,
        blurb: [
            "Expérimental : rééclaire les images upscalées avec DLSS 5.",
            "Nécessite DLSS ou RR et un pilote compatible, sinon repli.",
        ],
    },
    SettingSpec {
        id: SettingId::HdrPaperWhite,
        label: "Blanc de référence HDR",
        home: Tab::DisplayHdr,
        advanced: false,
        when: When::Now,
        control: Control::Slider,
        options: &[
            "80 nits", "100 nits", "120 nits", "150 nits", "180 nits", "200 nits", "203 nits",
            "220 nits", "250 nits", "300 nits", "350 nits", "400 nits", "450 nits", "500 nits",
        ],
        default: 6,
        blurb: [
            "Règle la luminosité des tons moyens hors pics en HDR.",
            "200 nits est la référence, ajustez selon l'éclairage ambiant.",
        ],
    },
    SettingSpec {
        id: SettingId::KbmEnabled,
        label: "Souris et clavier",
        home: Tab::Controls,
        advanced: false,
        when: When::Now,
        control: Control::Toggle,
        options: OFF_ON,
        default: 1,
        blurb: [
            "Active la souris et le clavier PC en plus des manettes.",
            "S'applique en direct sans redémarrer le jeu.",
        ],
    },
    SettingSpec {
        id: SettingId::KeyboardDriving,
        label: "Conduite au clavier",
        home: Tab::Controls,
        advanced: false,
        when: When::Now,
        control: Control::Toggle,
        options: OFF_ON,
        default: 0,
        blurb: [
            "W/S pour accélérer/freiner, Espace pour le frein à main.",
            "S'applique en direct sans redémarrer le jeu.",
        ],
    },
    SettingSpec {
        id: SettingId::HeatHaze,
        label: "Brume de chaleur",
        home: Tab::Graphics,
        advanced: false,
        when: When::Now,
        control: Control::Toggle,
        options: OFF_ON,
        default: 1,
        blurb: ["Active l'effet de distorsion thermique.", "Concerne les ondes de chaleur des véhicules et du décor."],
    },
    SettingSpec {
        id: SettingId::DepthOfField,
        label: "Profondeur de champ",
        home: Tab::Graphics,
        advanced: false,
        when: When::Now,
        control: Control::Toggle,
        options: OFF_ON,
        default: 1,
        blurb: ["Active le flou de profondeur de champ.", "Peut modifier la mise au point en cinématique et en jeu."],
    },
    SettingSpec {
        id: SettingId::Vignette,
        label: "Vignettage (bords sombres)",
        home: Tab::Graphics,
        advanced: false,
        when: When::Now,
        control: Control::Toggle,
        options: OFF_ON,
        default: 1,
        blurb: ["Active l'assombrissement des bords de l'écran.", "Désactivez-le pour enlever les bords sombres en direct."],
    },
    SettingSpec {
        id: SettingId::Resolution,
        label: "Résolution",
        home: Tab::DisplayHdr,
        advanced: false,
        when: When::Start,
        control: Control::Choice,
        options: &["Comme l'écran", "5120x2160", "3840x2160", "5120x1440", "3840x1600", "3440x1440", "2560x1600", "2560x1440", "2560x1080", "1920x1200", "1920x1080", "1664x936", "1280x720"],
        default: 0,
        blurb: ["Définit la taille d'affichage du jeu au démarrage.", "Comme l'écran reprend la taille d'écran du lanceur."],
    },
    SettingSpec {
        id: SettingId::Vsync,
        label: "VSync",
        home: Tab::DisplayHdr,
        advanced: false,
        when: When::Now,
        control: Control::Toggle,
        options: OFF_ON,
        default: 0,
        blurb: ["Synchronise l'affichage avec le rafraîchissement de l'écran.", "Les changements s'appliquent immédiatement."],
    },
    game_row!(
        VramLimit,
        Experimental,
        Choice,
        "Limite de mémoire vidéo",
        "Plafonne textures et réserves à une part de la mémoire GPU.",
        "Désactivé utilise le budget normal du moteur."
    ),
    game_row!(
        NvapiCvv,
        Experimental,
        Choice,
        "VRAM visible par le CPU (NVAPI CVV)",
        "VRAM visible par le CPU sur les cartes NVIDIA compatibles.",
        "Nécessite Resizable BAR. Redémarrage requis pour appliquer."
    ),
    SettingSpec {
        id: SettingId::RtGiUltra,
        label: "GI ray tracing Ultra",
        home: Tab::Experimental,
        advanced: false,
        when: When::Reset,
        control: Control::Toggle,
        options: OFF_ON,
        default: 0,
        blurb: [
            "Améliore la qualité de la lumière indirecte en ray tracing.",
            "Consomme plus de temps GPU et de mémoire vidéo.",
        ],
    },
    SettingSpec {
        id: SettingId::ControlPreset,
        label: "Préréglage clavier et souris",
        home: Tab::Controls,
        advanced: false,
        when: When::Now,
        control: Control::Choice,
        options: &["D'origine", "Vodka", "Classique", "Personnalisé"],
        default: 0,
        blurb: ["Choisit la disposition clavier et souris.", "Les changements s'appliquent immédiatement."],
    },
    SettingSpec {
        id: SettingId::FirstPerson,
        label: "Vue à la première personne",
        home: Tab::Controls,
        advanced: false,
        when: When::Now,
        control: Control::Toggle,
        options: OFF_ON,
        default: 0,
        blurb: ["Change la caméra du jeu. F7 la bascule aussi.", "S'applique à pied et au volant."],
    },
    SettingSpec {
        id: SettingId::TouchpadMap,
        label: "Gestes DualSense sur la carte",
        home: Tab::Controls,
        advanced: false,
        when: When::Now,
        control: Control::Toggle,
        options: OFF_ON,
        default: 1,
        blurb: ["Glissez pour déplacer la carte, pincez pour zoomer.", "Les clics du pavé tactile gardent leur fonction."],
    },
    SettingSpec {
        id: SettingId::PadFirstPerson,
        label: "Raccourci première personne",
        home: Tab::Controls,
        advanced: false,
        when: When::Now,
        control: Control::Choice,
        options: &["Désactivé", "Carré / X + croix bas", "L3 + R3", "Poignée droite Steam"],
        default: value::PAD_FIRST_PERSON_OFF,
        blurb: ["Bascule entre première et troisième personne à la manette.", "Les changements s'appliquent immédiatement."],
    },
    SettingSpec {
        id: SettingId::WindowMode,
        label: "Mode fenêtre",
        home: Tab::DisplayHdr,
        advanced: false,
        when: When::Now,
        control: Control::Choice,
        options: &["Fenêtre sans bordure", "Plein écran", "Fenêtré"],
        default: value::WINDOW_BORDERLESS,
        blurb: ["Choisit comment la fenêtre du jeu remplit l'écran.", "Les changements s'appliquent immédiatement."],
    },
    SettingSpec {
        id: SettingId::HdrBrightness,
        label: "Luminosité HDR",
        home: Tab::DisplayHdr,
        advanced: false,
        when: When::Now,
        control: Control::Slider,
        options: &[
            "0.50", "0.55", "0.60", "0.65", "0.70", "0.75", "0.80", "0.85", "0.90", "0.95", "1.00",
            "1.05", "1.10", "1.15", "1.20", "1.25", "1.30", "1.35", "1.40", "1.45", "1.50", "1.55",
            "1.60", "1.65", "1.70", "1.75", "1.80", "1.85", "1.90", "1.95", "2.00", "0.25", "2.50",
            "3.00", "4.00",
        ],
        default: value::HDR_BRIGHTNESS_NEUTRAL,
        blurb: [
            "Ajuste la luminosité HDR sous le pic.",
            "Les changements s'appliquent immédiatement.",
        ],
    },
    SettingSpec {
        id: SettingId::SharpenMode,
        label: "Mode de netteté",
        home: Tab::Graphics,
        advanced: false,
        when: When::Now,
        control: Control::Choice,
        options: &["NVIDIA NIS", "FidelityFX CAS"],
        default: value::SHARPEN_CAS,
        blurb: ["Choisit le filtre qui accentue la netteté de l'image.", "Les changements s'appliquent immédiatement."],
    },
    SettingSpec {
        id: SettingId::DsTriggers,
        label: "Gâchettes adaptatives DualSense",
        home: Tab::Controls,
        advanced: false,
        when: When::Now,
        control: Control::Toggle,
        options: OFF_ON,
        default: 1,
        blurb: ["Ajoute résistance et effets aux gâchettes DualSense.", "Les changements s'appliquent immédiatement."],
    },
    SettingSpec {
        id: SettingId::DsHaptics,
        label: "Retour haptique DualSense",
        home: Tab::Controls,
        advanced: false,
        when: When::Now,
        control: Control::Toggle,
        options: OFF_ON,
        default: 1,
        blurb: ["Joue l'audio du jeu via les moteurs haptiques DualSense.", "Les changements s'appliquent immédiatement."],
    },
    SettingSpec {
        id: SettingId::DsPs5Feel,
        label: "Sensations PS5 DualSense",
        home: Tab::Controls,
        advanced: false,
        when: When::Start,
        control: Control::Choice,
        options: &["Auto", "Activé", "Désactivé"],
        default: 0,
        blurb: [
            "Applique les réglages de vibration PS5 aux manettes DualSense",
            "uniquement. Auto le désactive pour les manettes Xbox.",
        ],
    },
    SettingSpec {
        id: SettingId::Achievements,
        label: "Succès",
        home: Tab::OverlayHud,
        advanced: false,
        when: When::Now,
        control: Control::Toggle,
        options: OFF_ON,
        default: 1,
        blurb: [
            "Suit les succès hors ligne et affiche l'onglet Succès.",
            "Désactivé : plus de capture de succès ni d'écriture disque.",
        ],
    },
    SettingSpec {
        id: SettingId::AimVignette,
        label: "Vignettage visée et vitesse",
        home: Tab::Graphics,
        advanced: false,
        when: When::Start,
        control: Control::Toggle,
        options: OFF_ON,
        default: 1,
        blurb: [
            "Assombrit les bords en visant ou à grande vitesse.",
            "Aussi coupé si Vignettage est désactivé. Prochain démarrage.",
        ],
    },
    SettingSpec {
        id: SettingId::PerfOverlayStyle,
        label: "Style du moniteur FPS",
        home: Tab::OverlayHud,
        advanced: false,
        when: When::Now,
        control: Control::Choice,
        options: &["Moderne", "Classique (v0.6.3)"],
        default: value::PERF_STYLE_MODERN,
        blurb: [
            "Barre moderne ou HUD verre dépoli de la v0.6.3.",
            "Classique montre les puces de fonctions et un graphe étendu.",
        ],
    },
    SettingSpec {
        id: SettingId::OverlayStyle,
        label: "Style du menu F10",
        home: Tab::OverlayHud,
        advanced: false,
        when: When::Now,
        control: Control::Choice,
        options: &["Moderne (v0.8)", "Classique (ancien OG)"],
        default: value::OVERLAY_STYLE_MODERN,
        blurb: [
            "Classique rétablit le menu F10 d'origine et toutes ses options.",
            "Appuyez sur M dedans pour le panneau compact.",
        ],
    },
    SettingSpec {
        id: SettingId::PerfCorner,
        label: "Coin de l'overlay",
        home: Tab::OverlayHud,
        advanced: false,
        when: When::Now,
        control: Control::Choice,
        options: &["Haut droite", "Haut centre", "Haut gauche", "Bas droite", "Bas gauche"],
        default: value::CORNER_TOP_RIGHT,
        blurb: [
            "Définit où le moniteur FPS se place à l'écran.",
            "Les changements s'appliquent immédiatement.",
        ],
    },
    SettingSpec {
        id: SettingId::ShaderToast,
        label: "Notification compilation shaders",
        home: Tab::OverlayHud,
        advanced: false,
        when: When::Now,
        control: Control::Toggle,
        options: OFF_ON,
        default: value::ON,
        blurb: [
            "Affiche l'état de compilation des shaders pendant le jeu.",
            "Désactivez pour masquer ces notifications en jeu.",
        ],
    },
    SettingSpec {
        id: SettingId::WeatherFix,
        label: "Correctif météo saisonnière",
        home: Tab::Experimental,
        advanced: false,
        when: When::Start,
        control: Control::Toggle,
        options: OFF_ON,
        default: 1,
        blurb: [
            "Corrige la météo saisonnière en gardant celle de l'histoire.",
            "Chapitres 1-3 secs par nature. Effet au prochain démarrage.",
        ],
    },
    SettingSpec {
        id: SettingId::RainFix,
        label: "Correctif pluie en exploration",
        home: Tab::Experimental,
        advanced: false,
        when: When::Now,
        control: Control::Toggle,
        options: OFF_ON,
        default: 1,
        blurb: [
            "Rétablit la pluie en exploration libre hors missions.",
            "Chapitres 1-3 secs par nature. S'applique en direct.",
        ],
    },
    SettingSpec {
        id: SettingId::FirstPersonFov,
        label: "FOV première personne (Expérimental)",
        home: Tab::Experimental,
        advanced: false,
        when: When::Now,
        control: Control::Slider,
        options: &["Désactivé", "60°", "61°", "62°", "63°", "64°", "65°", "66°", "67°", "68°", "69°", "70°", "71°", "72°", "73°", "74°", "75°", "76°", "77°", "78°", "79°", "80°", "81°", "82°", "83°", "84°", "85°", "86°", "87°", "88°", "89°", "90°", "91°", "92°", "93°", "94°", "95°", "96°", "97°", "98°", "99°", "100°", "101°", "102°", "103°", "104°", "105°", "106°", "107°", "108°", "109°", "110°", "111°", "112°", "113°", "114°", "115°", "116°", "117°", "118°", "119°", "120°"],
        default: 0,
        blurb: [
            "Expérimental : champ de vision horizontal de base en 16:9.",
            "Désactivé garde la vue du jeu. Version 1.0.2.1 uniquement.",
        ],
    },
    SettingSpec {
        id: SettingId::LookSensitivity,
        label: "Sensibilité de la souris",
        home: Tab::Controls,
        advanced: false,
        when: When::Now,
        control: Control::Choice,
        options: &["0.25", "0.5", "0.75", "1.0", "1.25", "1.5", "2.0", "3.0"],
        default: 3,
        blurb: ["Rotation de la caméra par pouce de déplacement de la souris.", "Enregistré dans controls.ini et appliqué en direct."],
    },
    SettingSpec {
        id: SettingId::InvertY,
        label: "Inverser l'axe Y souris",
        home: Tab::Controls,
        advanced: false,
        when: When::Now,
        control: Control::Toggle,
        options: OFF_ON,
        default: 0,
        blurb: ["Pousser la souris regarde vers le bas au lieu du haut.", "Enregistré dans controls.ini et appliqué en direct."],
    },
    SettingSpec {
        id: SettingId::WheelInvert,
        label: "Inverser la molette",
        home: Tab::Controls,
        advanced: false,
        when: When::Now,
        control: Control::Toggle,
        options: OFF_ON,
        default: 0,
        blurb: ["Inverse le sens de défilement des roues d'armes et radio.", "Enregistré dans controls.ini et appliqué en direct."],
    },
    SettingSpec {
        id: SettingId::VehicleAutoCenter,
        label: "Recentrage caméra véhicule",
        home: Tab::Controls,
        advanced: false,
        when: When::Now,
        control: Control::Choice,
        options: &["Activé", "Auto (1.5 s)", "Désactivé"],
        default: 0,
        blurb: ["Si la caméra de conduite revient derrière la voiture.", "Auto attend 1,5 s après un mouvement de la souris."],
    },
    SettingSpec {
        id: SettingId::MixedInput,
        label: "Entrées mixtes",
        home: Tab::Controls,
        advanced: false,
        when: When::Now,
        control: Control::Toggle,
        options: OFF_ON,
        default: 1,
        blurb: ["Permet de jouer manette, souris et clavier en même temps.", "Les changements s'appliquent immédiatement."],
    },
    SettingSpec {
        id: SettingId::TextureBias,
        label: "Biais LOD des textures",
        home: Tab::Graphics,
        advanced: true,
        when: When::Now,
        control: Control::Choice,
        options: &["Auto", "0", "0.25", "0.5", "0.75", "1", "1.25", "1.5", "2"],
        default: 0,
        blurb: ["Plus haut, des textures plus nettes sont choisies plus tôt.", "Les changements s'appliquent immédiatement."],
    },
    SettingSpec {
        id: SettingId::ViewDistance,
        label: "Distance d'affichage",
        home: Tab::Graphics,
        advanced: true,
        when: When::Now,
        control: Control::Choice,
        options: &["75%", "100%", "125%", "150%"],
        default: 1,
        blurb: ["Jusqu'où le jeu garde le détail complet du décor.", "Les changements s'appliquent immédiatement."],
    },
    SettingSpec {
        id: SettingId::SoftShadows,
        label: "Ombres douces",
        home: Tab::Graphics,
        advanced: true,
        when: When::Reset,
        control: Control::Choice,
        options: &["Par défaut", "Bas", "Moyen", "Élevé", "Ultra"],
        default: 0,
        blurb: ["Douceur des bords d'ombre, Par défaut garde celle du jeu.", "S'applique à la prochaine réinitialisation d'image."],
    },
    SettingSpec {
        id: SettingId::LodScale,
        label: "Échelle du niveau de détail",
        home: Tab::Graphics,
        advanced: true,
        when: When::Now,
        control: Control::Choice,
        options: &["Par défaut", "0.25", "0.5", "0.75", "1", "1.5", "2", "4"],
        default: 0,
        blurb: ["Règle quand les modèles lointains changent de détail.", "Les changements s'appliquent immédiatement."],
    },
    SettingSpec {
        id: SettingId::Aniso16,
        label: "Filtrage anisotrope 16x",
        home: Tab::Graphics,
        advanced: true,
        when: When::Start,
        control: Control::Toggle,
        options: OFF_ON,
        default: 1,
        blurb: ["Garde les textures nettes sous les angles rasants.", "Prend effet au prochain démarrage du jeu."],
    },
    SettingSpec {
        id: SettingId::HairTileShadows,
        label: "Ombres des cheveux",
        home: Tab::Graphics,
        advanced: true,
        when: When::Start,
        control: Control::Toggle,
        options: OFF_ON,
        default: 1,
        blurb: ["Auto-ombrage des cheveux des personnages.", "Prend effet au prochain démarrage du jeu."],
    },
    SettingSpec {
        id: SettingId::TreeTessellation,
        label: "Tessellation des arbres",
        home: Tab::Graphics,
        advanced: true,
        when: When::Start,
        control: Control::Toggle,
        options: OFF_ON,
        default: 0,
        blurb: ["Ajoute de la géométrie aux troncs et aux branches.", "Prend effet au prochain démarrage du jeu."],
    },
    SettingSpec {
        id: SettingId::DirectionalShadowQuality,
        label: "Qualité des ombres du soleil",
        home: Tab::Graphics,
        advanced: true,
        when: When::Reset,
        control: Control::Choice,
        options: &["Par défaut", "Bas", "Moyen", "Élevé", "Ultra"],
        default: 0,
        blurb: ["Résolution des ombres projetées par le soleil et la lune.", "S'applique à la prochaine réinitialisation d'image."],
    },
    SettingSpec {
        id: SettingId::SunShadowSharpness,
        label: "Netteté des ombres du soleil",
        home: Tab::Graphics,
        advanced: true,
        when: When::Now,
        control: Control::Choice,
        options: &["100%", "150%", "200%", "300%", "400%", "500%", "700%", "1000%", "2000%"],
        default: 0,
        blurb: ["Plus haut, le flou des bords d'ombre du soleil se resserre.", "Idéal avec ombres du soleil en Ultra. Effet immédiat."],
    },
    SettingSpec {
        id: SettingId::LocalShadowQuality,
        label: "Qualité des ombres locales",
        home: Tab::Graphics,
        advanced: true,
        when: When::Reset,
        control: Control::Choice,
        options: &["Par défaut", "Bas", "Moyen", "Élevé", "Ultra"],
        default: 0,
        blurb: ["Résolution des ombres des lampes et des phares.", "S'applique à la prochaine réinitialisation d'image."],
    },
    SettingSpec {
        id: SettingId::VolumetricsQuality,
        label: "Qualité des volumétriques",
        home: Tab::Graphics,
        advanced: true,
        when: When::Now,
        control: Control::Choice,
        options: &["Par défaut", "Bas", "Moyen", "Élevé", "Ultra"],
        default: 0,
        blurb: ["Détail du brouillard, de la brume et des rais de lumière.", "Les changements s'appliquent immédiatement."],
    },
    SettingSpec {
        id: SettingId::ReflectionQuality,
        label: "Qualité des reflets",
        home: Tab::Graphics,
        advanced: true,
        when: When::Reset,
        control: Control::Choice,
        options: &["Par défaut", "Bas", "Moyen", "Élevé", "Ultra"],
        default: 0,
        blurb: ["Détail des reflets sur le verre, les voitures et l'eau.", "S'applique à la prochaine réinitialisation d'image."],
    },
    SettingSpec {
        id: SettingId::WaterQuality,
        label: "Qualité de l'eau",
        home: Tab::Graphics,
        advanced: true,
        when: When::Now,
        control: Control::Choice,
        options: &["Par défaut", "Bas", "Moyen", "Élevé", "Ultra"],
        default: 0,
        blurb: ["Détail des surfaces d'eau et des vagues.", "Les changements s'appliquent immédiatement."],
    },
    SettingSpec {
        id: SettingId::CardBudget,
        label: "Budget mémoire graphique",
        home: Tab::Graphics,
        advanced: true,
        when: When::Now,
        control: Control::Choice,
        options: &["Par défaut", "4096 Mo", "6144 Mo", "8192 Mo", "10240 Mo", "12288 Mo"],
        default: 0,
        blurb: ["Mémoire vidéo que le jeu peut utiliser pour ses ressources.", "Les changements s'appliquent immédiatement."],
    },
    SettingSpec {
        id: SettingId::ScalingMode,
        label: "Échelle de rendu du jeu",
        home: Tab::Graphics,
        advanced: true,
        when: When::Reset,
        control: Control::Choice,
        options: &["Par défaut", "1/1", "1/2", "2/3", "3/4", "4/5", "5/6", "7/8", "9/10", "11/12", "14/15", "29/30"],
        default: 0,
        blurb: ["L'échelle de rendu propre au jeu avant upscaling.", "S'applique à la prochaine réinitialisation d'image."],
    },
    SettingSpec {
        id: SettingId::Taa,
        label: "Anticrénelage temporel (TAA)",
        home: Tab::Graphics,
        advanced: true,
        when: When::Reset,
        control: Control::Choice,
        options: &["Par défaut", "Désactivé", "Bas", "Élevé"],
        default: 0,
        blurb: ["Le TAA propre au jeu, les upscalers le remplacent.", "S'applique à la prochaine réinitialisation d'image."],
    },
    SettingSpec {
        id: SettingId::Gamma,
        label: "Gamma",
        home: Tab::Graphics,
        advanced: true,
        when: When::Now,
        control: Control::Slider,
        options: &["0", "1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "11", "12", "13", "14", "15", "16", "17", "18", "19", "20", "21", "22", "23", "24", "25", "26", "27", "28", "29", "30"],
        default: 15,
        blurb: ["Luminosité des zones sombres, 15 est la valeur du jeu.", "Les changements s'appliquent immédiatement."],
    },
    SettingSpec {
        id: SettingId::StreamBudget,
        label: "Budget de streaming",
        home: Tab::Graphics,
        advanced: true,
        when: When::Start,
        control: Control::Choice,
        options: &["Par défaut", "2000 Mo", "3000 Mo", "4000 Mo", "5000 Mo", "6000 Mo"],
        default: 0,
        blurb: ["Mémoire réservée au chargement du monde en déplacement.", "Prend effet au prochain démarrage du jeu."],
    },
    SettingSpec {
        id: SettingId::MotionBlurLimit,
        label: "Limite du flou de mouvement",
        home: Tab::Graphics,
        advanced: true,
        when: When::Now,
        control: Control::Choice,
        options: &["4", "8", "12", "16", "24", "32"],
        default: 3,
        blurb: ["Plus longue traînée de flou dessinée par le jeu.", "Les changements s'appliquent immédiatement."],
    },
    SettingSpec {
        id: SettingId::FramePacing,
        label: "Cadencement des images",
        home: Tab::DisplayHdr,
        advanced: true,
        when: When::Now,
        control: Control::Choice,
        options: &["Manuel", "Auto (VRR)"],
        default: 0,
        blurb: ["Auto (VRR) plafonne juste sous la plage de rafraîchissement.", "Les changements s'appliquent immédiatement."],
    },
    SettingSpec {
        id: SettingId::NoTearing,
        label: "Sans déchirure",
        home: Tab::DisplayHdr,
        advanced: true,
        when: When::Now,
        control: Control::Toggle,
        options: OFF_ON,
        default: 0,
        blurb: ["Attend l'écran pour que les images ne se déchirent jamais.", "Les changements s'appliquent immédiatement."],
    },
    SettingSpec {
        id: SettingId::SyncInterval,
        label: "Intervalle de synchro",
        home: Tab::DisplayHdr,
        advanced: true,
        when: When::Reset,
        control: Control::Choice,
        options: &["Par défaut", "1", "2", "3", "4"],
        default: 0,
        blurb: ["Rafraîchissements attendus par le jeu entre deux images.", "S'applique à la prochaine réinitialisation d'image."],
    },
    SettingSpec {
        id: SettingId::BackgroundFps,
        label: "FPS en arrière-plan",
        home: Tab::DisplayHdr,
        advanced: true,
        when: When::Now,
        control: Control::Choice,
        options: &["Sans limite", "10", "15", "20", "30", "40", "45", "60", "90", "120", "144", "165", "240"],
        default: 4,
        blurb: ["Plafond d'images quand la fenêtre du jeu est en arrière-plan.", "Les changements s'appliquent immédiatement."],
    },
    SettingSpec {
        id: SettingId::HdrAuto,
        label: "HDR automatique",
        home: Tab::DisplayHdr,
        advanced: true,
        when: When::Start,
        control: Control::Toggle,
        options: OFF_ON,
        default: 1,
        blurb: ["Active le HDR quand Windows l'a activé pour l'écran.", "Prend effet au prochain démarrage du jeu."],
    },
    SettingSpec {
        id: SettingId::HdrTonemap,
        label: "Mappage tonal HDR",
        home: Tab::DisplayHdr,
        advanced: true,
        when: When::Now,
        control: Control::Choice,
        options: &["Jeu", "Désactivé", "RenoDRT", "RenoDX", "PsychoV", "ACES", "DICE", "Reinhard"],
        default: 0,
        blurb: ["Comment les hautes lumières HDR sont adaptées à l'écran.", "Les changements s'appliquent immédiatement."],
    },
    SettingSpec {
        id: SettingId::DsHapticsGain,
        label: "Gain haptique DualSense",
        home: Tab::Controls,
        advanced: true,
        when: When::Now,
        control: Control::Choice,
        options: &["-12 dB", "-11 dB", "-10 dB", "-9 dB", "-8 dB", "-7 dB", "-6 dB", "-5 dB", "-4 dB", "-3 dB", "-2 dB", "-1 dB", "0 dB", "+1 dB", "+2 dB", "+3 dB", "+4 dB", "+5 dB", "+6 dB", "+7 dB", "+8 dB", "+9 dB", "+10 dB", "+11 dB", "+12 dB"],
        default: 12,
        blurb: ["Intensité du retour haptique DualSense.", "Les changements s'appliquent immédiatement."],
    },
    SettingSpec {
        id: SettingId::DsTriggerStrength,
        label: "Force des gâchettes DualSense",
        home: Tab::Controls,
        advanced: true,
        when: When::Now,
        control: Control::Choice,
        options: &["0%", "5%", "10%", "15%", "20%", "25%", "30%", "35%", "40%", "45%", "50%", "55%", "60%", "65%", "70%", "75%", "80%", "85%", "90%", "95%", "100%"],
        default: 20,
        blurb: ["Résistance des gâchettes adaptatives.", "Les changements s'appliquent immédiatement."],
    },
    SettingSpec {
        id: SettingId::DsTriggerRumble,
        label: "Vibration gâchettes DualSense",
        home: Tab::Controls,
        advanced: true,
        when: When::Now,
        control: Control::Toggle,
        options: OFF_ON,
        default: 1,
        blurb: ["Vibration dans les gâchettes adaptatives.", "Les changements s'appliquent immédiatement."],
    },
    SettingSpec {
        id: SettingId::DsSpeaker,
        label: "Haut-parleur DualSense",
        home: Tab::Controls,
        advanced: true,
        when: When::Now,
        control: Control::Toggle,
        options: OFF_ON,
        default: 1,
        blurb: ["Joue les sons du jeu sur le haut-parleur de la manette.", "Les changements s'appliquent immédiatement."],
    },
    SettingSpec {
        id: SettingId::DsSpeakerGain,
        label: "Gain haut-parleur DualSense",
        home: Tab::Controls,
        advanced: true,
        when: When::Now,
        control: Control::Choice,
        options: &["-12 dB", "-11 dB", "-10 dB", "-9 dB", "-8 dB", "-7 dB", "-6 dB", "-5 dB", "-4 dB", "-3 dB", "-2 dB", "-1 dB", "0 dB", "+1 dB", "+2 dB", "+3 dB", "+4 dB", "+5 dB", "+6 dB", "+7 dB", "+8 dB", "+9 dB", "+10 dB", "+11 dB", "+12 dB"],
        default: 12,
        blurb: ["Volume du haut-parleur de la manette.", "Les changements s'appliquent immédiatement."],
    },
    SettingSpec {
        id: SettingId::DsPoliceRadio,
        label: "Radio police DualSense",
        home: Tab::Controls,
        advanced: true,
        when: When::Now,
        control: Control::Toggle,
        options: OFF_ON,
        default: 1,
        blurb: ["Diffuse la radio de la police sur la manette.", "Les changements s'appliquent immédiatement."],
    },
    SettingSpec {
        id: SettingId::DsLightbar,
        label: "Barre lumineuse DualSense",
        home: Tab::Controls,
        advanced: true,
        when: When::Now,
        control: Control::Toggle,
        options: OFF_ON,
        default: 1,
        blurb: ["Éclaire la barre de la manette selon le jeu.", "Les changements s'appliquent immédiatement."],
    },
    SettingSpec {
        id: SettingId::HudSpecs,
        label: "Config système dans le HUD",
        home: Tab::OverlayHud,
        advanced: true,
        when: When::Now,
        control: Control::Toggle,
        options: OFF_ON,
        default: 0,
        blurb: ["Affiche les noms du CPU et du GPU dans le HUD étendu.", "Les changements s'appliquent immédiatement."],
    },
    SettingSpec {
        id: SettingId::DlssNrIntensity,
        label: "Intensité DLSS 5",
        home: Tab::Experimental,
        advanced: true,
        when: When::Now,
        control: Control::Choice,
        options: &["0%", "5%", "10%", "15%", "20%", "25%", "30%", "35%", "40%", "45%", "50%", "55%", "60%", "65%", "70%", "75%", "80%", "85%", "90%", "95%", "100%"],
        default: 20,
        blurb: ["Force globale du rendu neuronal DLSS 5.", "Les changements s'appliquent immédiatement."],
    },
    SettingSpec {
        id: SettingId::DlssNrStructure,
        label: "Structure DLSS 5",
        home: Tab::Experimental,
        advanced: true,
        when: When::Now,
        control: Control::Choice,
        options: &["0%", "5%", "10%", "15%", "20%", "25%", "30%", "35%", "40%", "45%", "50%", "55%", "60%", "65%", "70%", "75%", "80%", "85%", "90%", "95%", "100%"],
        default: 10,
        blurb: ["À quel point DLSS 5 remodèle le détail des surfaces.", "Les changements s'appliquent immédiatement."],
    },
    SettingSpec {
        id: SettingId::DlssNrTone,
        label: "Tonalité DLSS 5",
        home: Tab::Experimental,
        advanced: true,
        when: When::Now,
        control: Control::Choice,
        options: &["0%", "5%", "10%", "15%", "20%", "25%", "30%", "35%", "40%", "45%", "50%", "55%", "60%", "65%", "70%", "75%", "80%", "85%", "90%", "95%", "100%"],
        default: 10,
        blurb: ["À quel point DLSS 5 modifie couleur et contraste.", "Les changements s'appliquent immédiatement."],
    },
    SettingSpec {
        id: SettingId::DlssNrSkin,
        label: "Peau DLSS 5",
        home: Tab::Experimental,
        advanced: true,
        when: When::Now,
        control: Control::Choice,
        options: &["0%", "5%", "10%", "15%", "20%", "25%", "30%", "35%", "40%", "45%", "50%", "55%", "60%", "65%", "70%", "75%", "80%", "85%", "90%", "95%", "100%"],
        default: 10,
        blurb: ["À quel point DLSS 5 change le rendu de la peau.", "Les changements s'appliquent immédiatement."],
    },
    SettingSpec {
        id: SettingId::DlssNrBuild,
        label: "Version du modèle DLSS 5",
        home: Tab::Experimental,
        advanced: true,
        when: When::Start,
        control: Control::Choice,
        options: &["Auto", "FP8", "FP16"],
        default: 0,
        blurb: ["FP8 est plus rapide sur les cartes compatibles.", "Prend effet au prochain démarrage du jeu."],
    },
    SettingSpec {
        id: SettingId::FrameWarpWithFg,
        label: "Frame Warp avec génération",
        home: Tab::Experimental,
        advanced: true,
        when: When::Reset,
        control: Control::Toggle,
        options: OFF_ON,
        default: 0,
        blurb: ["Garde Frame Warp actif avec la génération d'images.", "S'applique à la prochaine réinitialisation d'image."],
    },
    SettingSpec {
        id: SettingId::MfgUnlocker,
        label: "Déblocage multi-génération",
        home: Tab::Experimental,
        advanced: true,
        when: When::Start,
        control: Control::Choice,
        options: &["Auto", "Désactivé"],
        default: 0,
        blurb: ["Permet la multi-génération d'images sur plus de cartes.", "Prend effet au prochain démarrage du jeu."],
    },
    SettingSpec {
        id: SettingId::WaterDisturberOrder,
        label: "Ordre des perturbations d'eau",
        home: Tab::Experimental,
        advanced: true,
        when: When::Start,
        control: Control::Toggle,
        options: OFF_ON,
        default: 1,
        blurb: ["Garde sillages et éclaboussures dessinés dans le bon ordre.", "Prend effet au prochain démarrage du jeu."],
    },
    SettingSpec {
        id: SettingId::LegacyAudioClamp,
        label: "Tampon audio d'origine",
        home: Tab::Experimental,
        advanced: false,
        when: When::Start,
        control: Control::Toggle,
        options: OFF_ON,
        default: 0,
        blurb: ["Utilise le tampon audio d'origine à 2 blocs en cas de souci.", "Prend effet au prochain démarrage du jeu."],
    },
    SettingSpec {
        id: SettingId::GraphicsPreset,
        label: "Préréglage graphique",
        home: Tab::Graphics,
        advanced: false,
        when: When::Reset,
        control: Control::Choice,
        options: PRESET_CHOICES,
        default: 0,
        blurb: ["Charge un modèle complet, toute retouche le rend Personnalisé.", "S'applique à la prochaine réinitialisation d'image."],
    },
    SettingSpec {
        id: SettingId::RawTweaks,
        label: "Réglages moteur bruts",
        home: Tab::Experimental,
        advanced: true,
        when: When::Now,
        control: Control::Toggle,
        options: OFF_ON,
        default: 0,
        blurb: ["Liste chaque champ du bloc de réglages du jeu.", "Des valeurs non prises en charge peuvent casser l'image."],
    },
    SettingSpec {
        id: SettingId::RawAmbientLightingQuality,
        label: "Qualité éclairage ambiant",
        home: Tab::Experimental,
        advanced: true,
        when: When::Reset,
        control: Control::Choice,
        options: &["Défaut du jeu", "Bas", "Moyen", "Élevé", "Ultra"],
        default: 0,
        blurb: ["Champ moteur 0x494, Défaut du jeu n'y touche pas.", "S'applique à la prochaine réinitialisation d'image."],
    },
    SettingSpec {
        id: SettingId::RawDesiredFps,
        label: "Fréquence d'images visée",
        home: Tab::Experimental,
        advanced: true,
        when: When::Start,
        control: Control::Choice,
        options: &["Défaut du jeu", "30", "40", "60"],
        default: 0,
        blurb: ["Champ moteur 0x49c, Défaut du jeu n'y touche pas.", "Prend effet au prochain démarrage du jeu."],
    },
    SettingSpec {
        id: SettingId::RawGlobalIlluminationQuality,
        label: "Qualité illumination globale",
        home: Tab::Experimental,
        advanced: true,
        when: When::Reset,
        control: Control::Choice,
        options: &["Défaut du jeu", "Bas", "Moyen", "Élevé", "Ultra"],
        default: 0,
        blurb: ["Champ moteur 0x4a8, Défaut du jeu n'y touche pas.", "S'applique à la prochaine réinitialisation d'image."],
    },
    SettingSpec {
        id: SettingId::RawGraphicsQualityPreset,
        label: "Préréglage qualité graphique",
        home: Tab::Experimental,
        advanced: true,
        when: When::Reset,
        control: Control::Choice,
        options: &["Défaut du jeu", "0", "1", "2", "3"],
        default: 0,
        blurb: ["Champ moteur 0x4ac, Défaut du jeu n'y touche pas.", "S'applique à la prochaine réinitialisation d'image."],
    },
    SettingSpec {
        id: SettingId::RawLightingQuality,
        label: "Qualité de l'éclairage",
        home: Tab::Experimental,
        advanced: true,
        when: When::Now,
        control: Control::Choice,
        options: &["Défaut du jeu", "Bas", "Moyen", "Élevé", "Ultra"],
        default: 0,
        blurb: ["Champ moteur 0x4b4, Défaut du jeu n'y touche pas.", "Les changements s'appliquent immédiatement."],
    },
    SettingSpec {
        id: SettingId::RawMirrorQuality,
        label: "Qualité des miroirs",
        home: Tab::Experimental,
        advanced: true,
        when: When::Reset,
        control: Control::Choice,
        options: &["Défaut du jeu", "Bas", "Moyen", "Élevé", "Ultra"],
        default: 0,
        blurb: ["Champ moteur 0x4bc, Défaut du jeu n'y touche pas.", "S'applique à la prochaine réinitialisation d'image."],
    },
    SettingSpec {
        id: SettingId::RawParticleQuality,
        label: "Qualité des particules",
        home: Tab::Experimental,
        advanced: true,
        when: When::Now,
        control: Control::Choice,
        options: &["Défaut du jeu", "Bas", "Moyen", "Élevé", "Ultra"],
        default: 0,
        blurb: ["Champ moteur 0x4c0, Défaut du jeu n'y touche pas.", "Les changements s'appliquent immédiatement."],
    },
    SettingSpec {
        id: SettingId::RawSubsurfaceScatterQuality,
        label: "Diffusion sous-surface",
        home: Tab::Experimental,
        advanced: true,
        when: When::Reset,
        control: Control::Choice,
        options: &["Défaut du jeu", "Bas", "Moyen", "Élevé", "Ultra"],
        default: 0,
        blurb: ["Champ moteur 0x4c8, Défaut du jeu n'y touche pas.", "S'applique à la prochaine réinitialisation d'image."],
    },
    SettingSpec {
        id: SettingId::RawTessellation,
        label: "Tessellation",
        home: Tab::Experimental,
        advanced: true,
        when: When::Start,
        control: Control::Choice,
        options: &["Défaut du jeu", "Bas", "Moyen", "Élevé", "Ultra"],
        default: 0,
        blurb: ["Champ moteur 0x4d0, Défaut du jeu n'y touche pas.", "Prend effet au prochain démarrage du jeu."],
    },
    SettingSpec {
        id: SettingId::RawTextureQuality,
        label: "Qualité des textures",
        home: Tab::Experimental,
        advanced: true,
        when: When::Start,
        control: Control::Choice,
        options: &["Défaut du jeu", "Bas", "Moyen", "Élevé", "Ultra"],
        default: 0,
        blurb: ["Champ moteur 0x4d4, Défaut du jeu n'y touche pas.", "Prend effet au prochain démarrage du jeu."],
    },
    SettingSpec {
        id: SettingId::RawAsyncComputeEnabled,
        label: "Calcul asynchrone",
        home: Tab::Experimental,
        advanced: true,
        when: When::Start,
        control: Control::Choice,
        options: &["Défaut du jeu", "Désactivé", "Activé"],
        default: 0,
        blurb: ["Champ moteur 0x4f0, Défaut du jeu n'y touche pas.", "Prend effet au prochain démarrage du jeu."],
    },
    SettingSpec {
        id: SettingId::RawAlphaTransmission,
        label: "Lumière à travers surfaces fines",
        home: Tab::Experimental,
        advanced: true,
        when: When::Now,
        control: Control::Choice,
        options: &["Défaut du jeu", "Bas", "Moyen", "Élevé", "Ultra"],
        default: 0,
        blurb: ["Champ moteur 0x4f4, Défaut du jeu n'y touche pas.", "Les changements s'appliquent immédiatement."],
    },
    SettingSpec {
        id: SettingId::RawBvhQuality,
        label: "Qualité BVH RT",
        home: Tab::Experimental,
        advanced: true,
        when: When::Reset,
        control: Control::Choice,
        options: &["Défaut du jeu", "Bas", "Moyen", "Élevé", "Ultra", "Ultra+ (palier 4)"],
        default: 0,
        blurb: ["Champ moteur 0x4f8, Défaut du jeu n'y touche pas.", "S'applique à la prochaine réinitialisation d'image."],
    },
    SettingSpec {
        id: SettingId::RawDamageModelsEnabled,
        label: "Modèles de dégâts",
        home: Tab::Experimental,
        advanced: true,
        when: When::Now,
        control: Control::Choice,
        options: &["Défaut du jeu", "Désactivé", "Activé"],
        default: 0,
        blurb: ["Champ moteur 0x4fc, Défaut du jeu n'y touche pas.", "Les changements s'appliquent immédiatement."],
    },
    SettingSpec {
        id: SettingId::RawDecalQuality,
        label: "Qualité des décalques",
        home: Tab::Experimental,
        advanced: true,
        when: When::Now,
        control: Control::Choice,
        options: &["Défaut du jeu", "Bas", "Moyen", "Élevé", "Ultra"],
        default: 0,
        blurb: ["Champ moteur 0x500, Défaut du jeu n'y touche pas.", "Les changements s'appliquent immédiatement."],
    },
    SettingSpec {
        id: SettingId::RawDecorationResolutionShift,
        label: "Décalage textures de décor",
        home: Tab::Experimental,
        advanced: true,
        when: When::Reset,
        control: Control::Choice,
        options: &["Défaut du jeu", "0", "1", "2", "3"],
        default: 0,
        blurb: ["Champ moteur 0x504, Défaut du jeu n'y touche pas.", "S'applique à la prochaine réinitialisation d'image."],
    },
    SettingSpec {
        id: SettingId::RawDeepsurfaceQuality,
        label: "Qualité surfaces profondes",
        home: Tab::Experimental,
        advanced: true,
        when: When::Reset,
        control: Control::Choice,
        options: &["Défaut du jeu", "Bas", "Moyen", "Élevé", "Ultra"],
        default: 0,
        blurb: ["Champ moteur 0x508, Défaut du jeu n'y touche pas.", "S'applique à la prochaine réinitialisation d'image."],
    },
    SettingSpec {
        id: SettingId::RawDirectionalScreenSpaceShadowQuality,
        label: "Ombres écran du soleil",
        home: Tab::Experimental,
        advanced: true,
        when: When::Now,
        control: Control::Choice,
        options: &["Défaut du jeu", "0", "1", "2", "3"],
        default: 0,
        blurb: ["Champ moteur 0x50c, Défaut du jeu n'y touche pas.", "Les changements s'appliquent immédiatement."],
    },
    SettingSpec {
        id: SettingId::RawFurDisplayQuality,
        label: "Qualité d'affichage fourrure",
        home: Tab::Experimental,
        advanced: true,
        when: When::Now,
        control: Control::Choice,
        options: &["Défaut du jeu", "Bas", "Moyen", "Élevé", "Ultra"],
        default: 0,
        blurb: ["Champ moteur 0x514, Défaut du jeu n'y touche pas.", "Les changements s'appliquent immédiatement."],
    },
    SettingSpec {
        id: SettingId::RawGrassLod,
        label: "Distance de détail de l'herbe",
        home: Tab::Experimental,
        advanced: true,
        when: When::Now,
        control: Control::Choice,
        options: &["Défaut du jeu", "0.25", "0.5", "0.75", "1", "1.5", "2", "4"],
        default: 0,
        blurb: ["Champ moteur 0x518, Défaut du jeu n'y touche pas.", "Les changements s'appliquent immédiatement."],
    },
    SettingSpec {
        id: SettingId::RawHairGpuMemoryBudget,
        label: "Budget mémoire cheveux",
        home: Tab::Experimental,
        advanced: true,
        when: When::Start,
        control: Control::Choice,
        options: &["Défaut du jeu", "Bas", "Moyen", "Élevé", "Ultra"],
        default: 0,
        blurb: ["Champ moteur 0x51c, Défaut du jeu n'y touche pas.", "Prend effet au prochain démarrage du jeu."],
    },
    SettingSpec {
        id: SettingId::RawHairSimulationQuality,
        label: "Qualité simulation cheveux",
        home: Tab::Experimental,
        advanced: true,
        when: When::Now,
        control: Control::Choice,
        options: &["Défaut du jeu", "Bas", "Moyen", "Élevé", "Ultra"],
        default: 0,
        blurb: ["Champ moteur 0x520, Défaut du jeu n'y touche pas.", "Les changements s'appliquent immédiatement."],
    },
    SettingSpec {
        id: SettingId::RawTexLodScaleGlobal,
        label: "Distance textures, tout",
        home: Tab::Experimental,
        advanced: true,
        when: When::Now,
        control: Control::Choice,
        options: &["Défaut du jeu", "0.25", "0.5", "0.75", "1", "1.5", "2", "4"],
        default: 0,
        blurb: ["Champ moteur 0x528, Défaut du jeu n'y touche pas.", "Les changements s'appliquent immédiatement."],
    },
    SettingSpec {
        id: SettingId::RawTexLodScaleMatHigh,
        label: "Distance textures, mat. haut",
        home: Tab::Experimental,
        advanced: true,
        when: When::Now,
        control: Control::Choice,
        options: &["Défaut du jeu", "0.0625", "0.125", "0.1875", "0.25", "0.375", "0.5", "1"],
        default: 0,
        blurb: ["Champ moteur 0x52c, Défaut du jeu n'y touche pas.", "Les changements s'appliquent immédiatement."],
    },
    SettingSpec {
        id: SettingId::RawTexLodScaleMatMed,
        label: "Distance textures, mat. moyen",
        home: Tab::Experimental,
        advanced: true,
        when: When::Now,
        control: Control::Choice,
        options: &["Défaut du jeu", "0.125", "0.25", "0.375", "0.5", "0.75", "1", "2"],
        default: 0,
        blurb: ["Champ moteur 0x530, Défaut du jeu n'y touche pas.", "Les changements s'appliquent immédiatement."],
    },
    SettingSpec {
        id: SettingId::RawTexLodScaleMatLow,
        label: "Distance textures, mat. bas",
        home: Tab::Experimental,
        advanced: true,
        when: When::Now,
        control: Control::Choice,
        options: &["Défaut du jeu", "0.25", "0.5", "0.75", "1", "1.5", "2", "4"],
        default: 0,
        blurb: ["Champ moteur 0x534, Défaut du jeu n'y touche pas.", "Les changements s'appliquent immédiatement."],
    },
    SettingSpec {
        id: SettingId::RawTexLodScaleBuildings,
        label: "Distance textures, bâtiments",
        home: Tab::Experimental,
        advanced: true,
        when: When::Now,
        control: Control::Choice,
        options: &["Défaut du jeu", "0.25", "0.5", "0.75", "1", "1.5", "2", "4"],
        default: 0,
        blurb: ["Champ moteur 0x538, Défaut du jeu n'y touche pas.", "Les changements s'appliquent immédiatement."],
    },
    SettingSpec {
        id: SettingId::RawTexLodScaleObjects,
        label: "Distance textures, objets",
        home: Tab::Experimental,
        advanced: true,
        when: When::Now,
        control: Control::Choice,
        options: &["Défaut du jeu", "0.25", "0.5", "0.75", "1", "1.5", "2", "4"],
        default: 0,
        blurb: ["Champ moteur 0x53c, Défaut du jeu n'y touche pas.", "Les changements s'appliquent immédiatement."],
    },
    SettingSpec {
        id: SettingId::RawTexLodScaleHd,
        label: "Distance textures, modèles HD",
        home: Tab::Experimental,
        advanced: true,
        when: When::Now,
        control: Control::Choice,
        options: &["Défaut du jeu", "0.25", "0.5", "0.75", "1", "1.5", "2", "4"],
        default: 0,
        blurb: ["Champ moteur 0x540, Défaut du jeu n'y touche pas.", "Les changements s'appliquent immédiatement."],
    },
    SettingSpec {
        id: SettingId::RawTexLodScaleOrphanHd,
        label: "Distance textures, HD isolés",
        home: Tab::Experimental,
        advanced: true,
        when: When::Now,
        control: Control::Choice,
        options: &["Défaut du jeu", "0.25", "0.5", "0.75", "1", "1.5", "2", "4"],
        default: 0,
        blurb: ["Champ moteur 0x544, Défaut du jeu n'y touche pas.", "Les changements s'appliquent immédiatement."],
    },
    SettingSpec {
        id: SettingId::RawTexLodScaleLod,
        label: "Distance textures, lointain",
        home: Tab::Experimental,
        advanced: true,
        when: When::Now,
        control: Control::Choice,
        options: &["Défaut du jeu", "0.5", "1", "1.5", "2", "3", "4", "8"],
        default: 0,
        blurb: ["Champ moteur 0x548, Défaut du jeu n'y touche pas.", "Les changements s'appliquent immédiatement."],
    },
    SettingSpec {
        id: SettingId::RawTexLodScaleSlod1,
        label: "Distance textures, loin 1",
        home: Tab::Experimental,
        advanced: true,
        when: When::Now,
        control: Control::Choice,
        options: &["Défaut du jeu", "1", "2", "3", "4", "6", "8", "16"],
        default: 0,
        blurb: ["Champ moteur 0x54c, Défaut du jeu n'y touche pas.", "Les changements s'appliquent immédiatement."],
    },
    SettingSpec {
        id: SettingId::RawTexLodScaleSlod2,
        label: "Distance textures, loin 2",
        home: Tab::Experimental,
        advanced: true,
        when: When::Now,
        control: Control::Choice,
        options: &["Défaut du jeu", "2", "4", "6", "8", "12", "16", "32"],
        default: 0,
        blurb: ["Champ moteur 0x550, Défaut du jeu n'y touche pas.", "Les changements s'appliquent immédiatement."],
    },
    SettingSpec {
        id: SettingId::RawTexLodScaleSlod3,
        label: "Distance textures, loin 3",
        home: Tab::Experimental,
        advanced: true,
        when: When::Now,
        control: Control::Choice,
        options: &["Défaut du jeu", "4", "8", "12", "16", "24", "32", "64"],
        default: 0,
        blurb: ["Champ moteur 0x554, Défaut du jeu n'y touche pas.", "Les changements s'appliquent immédiatement."],
    },
    SettingSpec {
        id: SettingId::RawTexLodScaleSlod4,
        label: "Distance textures, loin 4",
        home: Tab::Experimental,
        advanced: true,
        when: When::Now,
        control: Control::Choice,
        options: &["Défaut du jeu", "8", "16", "24", "32", "48", "64", "128"],
        default: 0,
        blurb: ["Champ moteur 0x558, Défaut du jeu n'y touche pas.", "Les changements s'appliquent immédiatement."],
    },
    SettingSpec {
        id: SettingId::RawSmallCullThreshold,
        label: "Taille d'élagage petits objets",
        home: Tab::Experimental,
        advanced: true,
        when: When::Now,
        control: Control::Choice,
        options: &["Défaut du jeu", "0", "0.5", "1", "2", "4"],
        default: 0,
        blurb: ["Champ moteur 0x55c, Défaut du jeu n'y touche pas.", "Les changements s'appliquent immédiatement."],
    },
    SettingSpec {
        id: SettingId::RawMaxTexUpgradesPerFrame,
        label: "Mises à niveau texture/image",
        home: Tab::Experimental,
        advanced: true,
        when: When::Now,
        control: Control::Choice,
        options: &["Défaut du jeu", "1", "2", "5", "10", "20", "40"],
        default: 0,
        blurb: ["Champ moteur 0x560, Défaut du jeu n'y touche pas.", "Les changements s'appliquent immédiatement."],
    },
    SettingSpec {
        id: SettingId::RawTextureStreamingQuality,
        label: "Qualité streaming textures",
        home: Tab::Experimental,
        advanced: true,
        when: When::Reset,
        control: Control::Choice,
        options: &["Défaut du jeu", "Bas", "Moyen", "Élevé", "Ultra"],
        default: 0,
        blurb: ["Champ moteur 0x564, Défaut du jeu n'y touche pas.", "S'applique à la prochaine réinitialisation d'image."],
    },
    SettingSpec {
        id: SettingId::RawLensFlaresScreenResDivExponent,
        label: "Décalage résolution halos",
        home: Tab::Experimental,
        advanced: true,
        when: When::Reset,
        control: Control::Choice,
        options: &["Défaut du jeu", "0", "1", "2", "3", "4"],
        default: 0,
        blurb: ["Champ moteur 0x568, Défaut du jeu n'y touche pas.", "S'applique à la prochaine réinitialisation d'image."],
    },
    SettingSpec {
        id: SettingId::RawParticleLightingQuality,
        label: "Qualité éclairage particules",
        home: Tab::Experimental,
        advanced: true,
        when: When::Reset,
        control: Control::Choice,
        options: &["Défaut du jeu", "Bas", "Moyen", "Élevé", "Ultra"],
        default: 0,
        blurb: ["Champ moteur 0x578, Défaut du jeu n'y touche pas.", "S'applique à la prochaine réinitialisation d'image."],
    },
    SettingSpec {
        id: SettingId::RawPedMaxTextureQuality,
        label: "Limite textures personnages",
        home: Tab::Experimental,
        advanced: true,
        when: When::Now,
        control: Control::Choice,
        options: &["Défaut du jeu", "Bas", "Moyen", "Élevé", "Ultra"],
        default: 0,
        blurb: ["Champ moteur 0x57c, Défaut du jeu n'y touche pas.", "Les changements s'appliquent immédiatement."],
    },
    SettingSpec {
        id: SettingId::RawPedPropMaxTextureQuality,
        label: "Limite textures accessoires",
        home: Tab::Experimental,
        advanced: true,
        when: When::Now,
        control: Control::Choice,
        options: &["Défaut du jeu", "Bas", "Moyen", "Élevé", "Ultra"],
        default: 0,
        blurb: ["Champ moteur 0x580, Défaut du jeu n'y touche pas.", "Les changements s'appliquent immédiatement."],
    },
    SettingSpec {
        id: SettingId::RawPomQuality,
        label: "Qualité occlusion parallaxe",
        home: Tab::Experimental,
        advanced: true,
        when: When::Now,
        control: Control::Choice,
        options: &["Défaut du jeu", "Bas", "Moyen", "Élevé", "Ultra"],
        default: 0,
        blurb: ["Champ moteur 0x584, Défaut du jeu n'y touche pas.", "Les changements s'appliquent immédiatement."],
    },
    SettingSpec {
        id: SettingId::RawRtDirectionalShadows,
        label: "Ombres du soleil ray tracing",
        home: Tab::Experimental,
        advanced: true,
        when: When::Start,
        control: Control::Choice,
        options: &["Défaut du jeu", "Bas", "Moyen", "Élevé", "Ultra"],
        default: 0,
        blurb: ["Champ moteur 0x588, Défaut du jeu n'y touche pas.", "Prend effet au prochain démarrage du jeu."],
    },
    SettingSpec {
        id: SettingId::RawRtLocalShadows,
        label: "Ombres locales ray tracing",
        home: Tab::Experimental,
        advanced: true,
        when: When::Start,
        control: Control::Choice,
        options: &["Défaut du jeu", "Bas", "Moyen", "Élevé", "Ultra"],
        default: 0,
        blurb: ["Champ moteur 0x58c, Défaut du jeu n'y touche pas.", "Prend effet au prochain démarrage du jeu."],
    },
    SettingSpec {
        id: SettingId::RawRtLodLightShadows,
        label: "Lumières lointaines ray tracing",
        home: Tab::Experimental,
        advanced: true,
        when: When::Start,
        control: Control::Choice,
        options: &["Défaut du jeu", "Désactivé", "Activé"],
        default: 0,
        blurb: ["Champ moteur 0x590, Défaut du jeu n'y touche pas.", "Prend effet au prochain démarrage du jeu."],
    },
    SettingSpec {
        id: SettingId::RawRtDynamicShadows,
        label: "Ombres mobiles ray tracing",
        home: Tab::Experimental,
        advanced: true,
        when: When::Start,
        control: Control::Choice,
        options: &["Défaut du jeu", "Désactivé", "Activé"],
        default: 0,
        blurb: ["Champ moteur 0x591, Défaut du jeu n'y touche pas.", "Prend effet au prochain démarrage du jeu."],
    },
    SettingSpec {
        id: SettingId::RawShadowAlphaShadowQuality,
        label: "Qualité ombres translucides",
        home: Tab::Experimental,
        advanced: true,
        when: When::Now,
        control: Control::Choice,
        options: &["Défaut du jeu", "Bas", "Moyen", "Élevé", "Ultra"],
        default: 0,
        blurb: ["Champ moteur 0x59c, Défaut du jeu n'y touche pas.", "Les changements s'appliquent immédiatement."],
    },
    SettingSpec {
        id: SettingId::RawShadowAlphaTintedShadows,
        label: "Ombres translucides teintées",
        home: Tab::Experimental,
        advanced: true,
        when: When::Now,
        control: Control::Choice,
        options: &["Défaut du jeu", "Désactivé", "Activé"],
        default: 0,
        blurb: ["Champ moteur 0x5a0, Défaut du jeu n'y touche pas.", "Les changements s'appliquent immédiatement."],
    },
    SettingSpec {
        id: SettingId::RawShadowGrassShadows,
        label: "Ombres de l'herbe",
        home: Tab::Experimental,
        advanced: true,
        when: When::Now,
        control: Control::Choice,
        options: &["Défaut du jeu", "Bas", "Moyen", "Élevé", "Ultra"],
        default: 0,
        blurb: ["Champ moteur 0x5a4, Défaut du jeu n'y touche pas.", "Les changements s'appliquent immédiatement."],
    },
    SettingSpec {
        id: SettingId::RawShadowLongShadows,
        label: "Ombres longues",
        home: Tab::Experimental,
        advanced: true,
        when: When::Now,
        control: Control::Choice,
        options: &["Défaut du jeu", "Désactivé", "Activé"],
        default: 0,
        blurb: ["Champ moteur 0x5a8, Défaut du jeu n'y touche pas.", "Les changements s'appliquent immédiatement."],
    },
    SettingSpec {
        id: SettingId::RawShadowParticleShadows,
        label: "Ombres des particules",
        home: Tab::Experimental,
        advanced: true,
        when: When::Now,
        control: Control::Choice,
        options: &["Défaut du jeu", "Désactivé", "Activé"],
        default: 0,
        blurb: ["Champ moteur 0x5a9, Défaut du jeu n'y touche pas.", "Les changements s'appliquent immédiatement."],
    },
    SettingSpec {
        id: SettingId::RawSharpenIntensity,
        label: "Force de netteté (av.)",
        home: Tab::Experimental,
        advanced: true,
        when: When::Now,
        control: Control::Choice,
        options: &["Défaut du jeu", "0", "0.25", "0.5", "0.75", "1", "1.25", "1.5", "2"],
        default: 0,
        blurb: ["Champ moteur 0x5b4, Défaut du jeu n'y touche pas.", "Les changements s'appliquent immédiatement."],
    },
    SettingSpec {
        id: SettingId::RawSsroSampleCount,
        label: "Échantillons espace écran",
        home: Tab::Experimental,
        advanced: true,
        when: When::Now,
        control: Control::Choice,
        options: &["Défaut du jeu", "1", "2", "4", "8"],
        default: 0,
        blurb: ["Champ moteur 0x5b8, Défaut du jeu n'y touche pas.", "Les changements s'appliquent immédiatement."],
    },
    SettingSpec {
        id: SettingId::RawTransferQueuesEnabled,
        label: "Files de transfert",
        home: Tab::Experimental,
        advanced: true,
        when: When::Start,
        control: Control::Choice,
        options: &["Défaut du jeu", "Désactivé", "Activé"],
        default: 0,
        blurb: ["Champ moteur 0x5c4, Défaut du jeu n'y touche pas.", "Prend effet au prochain démarrage du jeu."],
    },
    SettingSpec {
        id: SettingId::RawTreeQuality,
        label: "Qualité des arbres",
        home: Tab::Experimental,
        advanced: true,
        when: When::Now,
        control: Control::Choice,
        options: &["Défaut du jeu", "Bas", "Moyen", "Élevé", "Ultra"],
        default: 0,
        blurb: ["Champ moteur 0x5c8, Défaut du jeu n'y touche pas.", "Les changements s'appliquent immédiatement."],
    },
    SettingSpec {
        id: SettingId::RawImposterQuality,
        label: "Qualité des imposteurs",
        home: Tab::Experimental,
        advanced: true,
        when: When::Now,
        control: Control::Choice,
        options: &["Défaut du jeu", "Bas", "Moyen", "Élevé", "Ultra"],
        default: 0,
        blurb: ["Champ moteur 0x5d0, Défaut du jeu n'y touche pas.", "Les changements s'appliquent immédiatement."],
    },
    SettingSpec {
        id: SettingId::RawVehicleLodBias,
        label: "Biais de détail véhicules",
        home: Tab::Experimental,
        advanced: true,
        when: When::Now,
        control: Control::Choice,
        options: &["Défaut du jeu", "-1", "-0.5", "0", "0.5", "1"],
        default: 0,
        blurb: ["Champ moteur 0x5d4, Défaut du jeu n'y touche pas.", "Les changements s'appliquent immédiatement."],
    },
    SettingSpec {
        id: SettingId::RawVehicleMaxTextureQuality,
        label: "Limite textures véhicules",
        home: Tab::Experimental,
        advanced: true,
        when: When::Now,
        control: Control::Choice,
        options: &["Défaut du jeu", "Bas", "Moyen", "Élevé", "Ultra"],
        default: 0,
        blurb: ["Champ moteur 0x5d8, Défaut du jeu n'y touche pas.", "Les changements s'appliquent immédiatement."],
    },
    SettingSpec {
        id: SettingId::RawVehicleHdCount,
        label: "Véhicules haute définition",
        home: Tab::Experimental,
        advanced: true,
        when: When::Now,
        control: Control::Choice,
        options: &["Défaut du jeu", "0", "1", "2", "3", "4", "6", "8"],
        default: 0,
        blurb: ["Champ moteur 0x5dc, Défaut du jeu n'y touche pas.", "Les changements s'appliquent immédiatement."],
    },
    SettingSpec {
        id: SettingId::RawVolumetricsLightingQuality,
        label: "Qualité éclairage volumétrique",
        home: Tab::Experimental,
        advanced: true,
        when: When::Reset,
        control: Control::Choice,
        options: &["Défaut du jeu", "Bas", "Moyen", "Élevé", "Ultra"],
        default: 0,
        blurb: ["Champ moteur 0x5e0, Défaut du jeu n'y touche pas.", "S'applique à la prochaine réinitialisation d'image."],
    },
    SettingSpec {
        id: SettingId::RawVolumetricsRaymarchQuality,
        label: "Qualité ray-march volumétrique",
        home: Tab::Experimental,
        advanced: true,
        when: When::Reset,
        control: Control::Choice,
        options: &["Défaut du jeu", "Bas", "Moyen", "Élevé", "Ultra"],
        default: 0,
        blurb: ["Champ moteur 0x5e4, Défaut du jeu n'y touche pas.", "S'applique à la prochaine réinitialisation d'image."],
    },
    SettingSpec {
        id: SettingId::RawVolumetricsRaymarchResolutionUnclamped,
        label: "Volumétrique pleine résolution",
        home: Tab::Experimental,
        advanced: true,
        when: When::Reset,
        control: Control::Choice,
        options: &["Défaut du jeu", "Désactivé", "Activé"],
        default: 0,
        blurb: ["Champ moteur 0x5e8, Défaut du jeu n'y touche pas.", "S'applique à la prochaine réinitialisation d'image."],
    },
    SettingSpec {
        id: SettingId::RawWaterLightingQuality,
        label: "Qualité éclairage de l'eau",
        home: Tab::Experimental,
        advanced: true,
        when: When::Reset,
        control: Control::Choice,
        options: &["Défaut du jeu", "Bas", "Moyen", "Élevé", "Ultra"],
        default: 0,
        blurb: ["Champ moteur 0x5ec, Défaut du jeu n'y touche pas.", "S'applique à la prochaine réinitialisation d'image."],
    },
    SettingSpec {
        id: SettingId::RawWaterReflectionResX,
        label: "Largeur reflets de l'eau",
        home: Tab::Experimental,
        advanced: true,
        when: When::Reset,
        control: Control::Choice,
        options: &["Défaut du jeu", "256", "512", "1024", "2048"],
        default: 0,
        blurb: ["Champ moteur 0x5f0, Défaut du jeu n'y touche pas.", "S'applique à la prochaine réinitialisation d'image."],
    },
    SettingSpec {
        id: SettingId::RawWaterReflectionResY,
        label: "Hauteur reflets de l'eau",
        home: Tab::Experimental,
        advanced: true,
        when: When::Reset,
        control: Control::Choice,
        options: &["Défaut du jeu", "128", "256", "512", "1024"],
        default: 0,
        blurb: ["Champ moteur 0x5f4, Défaut du jeu n'y touche pas.", "S'applique à la prochaine réinitialisation d'image."],
    },
    SettingSpec {
        id: SettingId::RawWaterReflectionSsr,
        label: "Reflets écran de l'eau",
        home: Tab::Experimental,
        advanced: true,
        when: When::Now,
        control: Control::Choice,
        options: &["Défaut du jeu", "Désactivé", "Activé"],
        default: 0,
        blurb: ["Champ moteur 0x5f8, Défaut du jeu n'y touche pas.", "Les changements s'appliquent immédiatement."],
    },
    SettingSpec {
        id: SettingId::RawWaterSimulationQuality,
        label: "Qualité simulation de l'eau",
        home: Tab::Experimental,
        advanced: true,
        when: When::Reset,
        control: Control::Choice,
        options: &["Défaut du jeu", "Bas", "Moyen", "Élevé", "Ultra"],
        default: 0,
        blurb: ["Champ moteur 0x604, Défaut du jeu n'y touche pas.", "S'applique à la prochaine réinitialisation d'image."],
    },
    SettingSpec {
        id: SettingId::RawWaterSurfaceWaveSimQuality,
        label: "Simulation des vagues",
        home: Tab::Experimental,
        advanced: true,
        when: When::Reset,
        control: Control::Choice,
        options: &["Défaut du jeu", "Bas", "Moyen", "Élevé", "Ultra"],
        default: 0,
        blurb: ["Champ moteur 0x608, Défaut du jeu n'y touche pas.", "S'applique à la prochaine réinitialisation d'image."],
    },
    SettingSpec {
        id: SettingId::RawWaterTessellationQuality,
        label: "Tessellation de l'eau",
        home: Tab::Experimental,
        advanced: true,
        when: When::Start,
        control: Control::Choice,
        options: &["Défaut du jeu", "Bas", "Moyen", "Élevé", "Ultra"],
        default: 0,
        blurb: ["Champ moteur 0x60c, Défaut du jeu n'y touche pas.", "Prend effet au prochain démarrage du jeu."],
    },
    SettingSpec {
        id: SettingId::RawWeaponMaxTextureQuality,
        label: "Limite textures armes",
        home: Tab::Experimental,
        advanced: true,
        when: When::Now,
        control: Control::Choice,
        options: &["Défaut du jeu", "Bas", "Moyen", "Élevé", "Ultra"],
        default: 0,
        blurb: ["Champ moteur 0x610, Défaut du jeu n'y touche pas.", "Les changements s'appliquent immédiatement."],
    },
    SettingSpec {
        id: SettingId::RawWorldHeightShadowQuality,
        label: "Qualité ombres carte de hauteur",
        home: Tab::Experimental,
        advanced: true,
        when: When::Now,
        control: Control::Choice,
        options: &["Défaut du jeu", "0", "1", "2", "3"],
        default: 0,
        blurb: ["Champ moteur 0x614, Défaut du jeu n'y touche pas.", "Les changements s'appliquent immédiatement."],
    },
    SettingSpec {
        id: SettingId::RawMapMsaa,
        label: "Multi-échantillonnage carte",
        home: Tab::Experimental,
        advanced: true,
        when: When::Start,
        control: Control::Choice,
        options: &["Défaut du jeu", "Désactivé", "Activé"],
        default: 0,
        blurb: ["Champ moteur 0x618, Défaut du jeu n'y touche pas.", "Prend effet au prochain démarrage du jeu."],
    },
    SettingSpec {
        id: SettingId::RawVrsEnabled,
        label: "Ombrage à taux variable (VRS)",
        home: Tab::Experimental,
        advanced: true,
        when: When::Start,
        control: Control::Choice,
        options: &["Défaut du jeu", "Désactivé", "Activé"],
        default: 0,
        blurb: ["Champ moteur 0x619, Défaut du jeu n'y touche pas.", "Prend effet au prochain démarrage du jeu."],
    },
    SettingSpec {
        id: SettingId::RawTimecycleQuality,
        label: "Qualité du cycle jour/nuit",
        home: Tab::Experimental,
        advanced: true,
        when: When::Now,
        control: Control::Choice,
        options: &["Défaut du jeu", "Bas", "Moyen", "Élevé", "Ultra"],
        default: 0,
        blurb: ["Champ moteur 0x61c, Défaut du jeu n'y touche pas.", "Les changements s'appliquent immédiatement."],
    },
    SettingSpec {
        id: SettingId::RawManualMipBias,
        label: "Biais de niveau de texture",
        home: Tab::Experimental,
        advanced: true,
        when: When::Now,
        control: Control::Choice,
        options: &["Défaut du jeu", "-2", "-1", "-0.5", "0", "0.5", "1"],
        default: 0,
        blurb: ["S'ajoute au biais LOD de texture de l'upscaler.", "Négatif accentue. Positif adoucit."],
    },
    game_row!(
        HdrExposure,
        DisplayHdr,
        Slider,
        "Exposition HDR",
        "Ajuste la luminosité globale de la scène HDR.",
        "S'applique en direct quand l'étalonnage HDR est actif."
    ),
    game_row!(
        HdrHighlights,
        DisplayHdr,
        Slider,
        "Hautes lumières HDR",
        "Change la luminosité des zones les plus claires.",
        "S'applique en direct quand l'étalonnage HDR est actif."
    ),
    game_row!(
        HdrShadows,
        DisplayHdr,
        Slider,
        "Ombres HDR",
        "Change la luminosité des zones les plus sombres.",
        "S'applique en direct quand l'étalonnage HDR est actif."
    ),
    game_row!(
        HdrContrast,
        DisplayHdr,
        Slider,
        "Contraste HDR",
        "Change l'écart entre les tons clairs et sombres.",
        "S'applique en direct quand l'étalonnage HDR est actif."
    ),
    game_row!(
        HdrSaturation,
        DisplayHdr,
        Slider,
        "Saturation HDR",
        "Change l'intensité globale des couleurs en HDR.",
        "S'applique en direct quand l'étalonnage HDR est actif."
    ),
    game_row!(
        HdrHighlightSaturation,
        DisplayHdr,
        Slider,
        "Saturation hautes lumières HDR",
        "Change l'intensité des couleurs dans les hautes lumières.",
        "S'applique en direct quand l'étalonnage HDR est actif."
    ),
    game_row!(
        HdrBlowout,
        DisplayHdr,
        Slider,
        "Blanchiment hautes lumières HDR",
        "Ajuste le passage des couleurs vives vers le blanc.",
        "S'applique en direct quand l'étalonnage HDR est actif."
    ),
    game_row!(
        HdrBlackFloor,
        DisplayHdr,
        Slider,
        "Niveau de noir HDR",
        "Relève le niveau de noir le plus profond en HDR.",
        "S'applique en direct quand l'étalonnage HDR est actif."
    ),
    game_row!(
        HdrVignette,
        DisplayHdr,
        Slider,
        "Vignettage HDR",
        "Change l'assombrissement des bords de l'image.",
        "S'applique en direct quand l'étalonnage HDR est actif."
    ),
    game_row!(
        HdrDither,
        DisplayHdr,
        Slider,
        "Tramage HDR",
        "Ajoute un bruit fin pour réduire les bandes des dégradés.",
        "S'applique en direct quand l'étalonnage HDR est actif."
    ),
    game_row!(
        HdrHueCorrection,
        DisplayHdr,
        Slider,
        "Correction de teinte HDR",
        "Ajuste la fidélité de teinte des couleurs vives.",
        "S'applique en direct quand l'étalonnage HDR est actif."
    ),
    game_row!(
        HdrGradeStrength,
        DisplayHdr,
        Slider,
        "Force de l'étalonnage HDR",
        "Ajuste la force de l'étalonnage couleur du jeu.",
        "S'applique en direct quand l'étalonnage HDR est actif."
    ),
    game_row!(
        HdrWhiteClip,
        DisplayHdr,
        Slider,
        "Écrêtage du blanc HDR",
        "Ajuste où le mappage tonal écrête les blancs vifs.",
        "S'applique en direct quand l'étalonnage HDR est actif."
    ),
    game_row!(
        HdrGammaCorrection,
        DisplayHdr,
        Choice,
        "Correction gamma HDR",
        "Choisit la correction gamma appliquée à l'étalonnage.",
        "S'applique en direct quand l'étalonnage HDR est actif."
    ),
    game_row!(
        HdrHueProcessor,
        DisplayHdr,
        Choice,
        "Processeur de teinte HDR",
        "Choisit le modèle colorimétrique de correction de teinte.",
        "S'applique en direct quand l'étalonnage HDR est actif."
    ),
    game_row!(
        HdrPerChannel,
        DisplayHdr,
        Choice,
        "Mappage tonal HDR par canal",
        "Mappe chaque canal de couleur séparément si activé.",
        "S'applique en direct quand l'étalonnage HDR est actif."
    ),
    game_row!(
        HdrBlowoutRestoration,
        DisplayHdr,
        Slider,
        "Restauration blanchiment HDR",
        "Restaure la couleur des zones claires au mappage tonal.",
        "S'applique en direct quand l'étalonnage HDR est actif."
    ),
    game_row!(
        HdrSaturationCorrection,
        DisplayHdr,
        Slider,
        "Correction saturation HDR",
        "Ajuste la compensation de saturation de l'étalonnage HDR.",
        "S'applique en direct quand l'étalonnage HDR est actif."
    ),
    game_row!(
        HdrGradeHueCorrection,
        DisplayHdr,
        Slider,
        "Teinte de l'étalonnage HDR",
        "Réduit les dérives de teinte de l'étalonnage du jeu.",
        "S'applique en direct quand l'étalonnage HDR est actif."
    ),
    game_row!(
        HdrRenodxUpgrade,
        DisplayHdr,
        Choice,
        "Étalonnage HDR (RenoDX)",
        "RenoDX transpose l'étalonnage SDR du jeu en HDR.",
        "S'applique en direct quand l'étalonnage HDR est actif."
    ),
    SettingSpec {
        id: SettingId::MotionBlurScale,
        label: "Force du flou de mouvement",
        home: Tab::Graphics,
        advanced: true,
        when: When::Now,
        control: Control::Choice,
        options: &["25%", "50%", "75%", "100%", "150%", "200%"],
        default: 3,
        blurb: [
            "Règle la durée d'obturation si le flou de mouvement est actif.",
            "Les changements s'appliquent immédiatement.",
        ],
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

    pub(crate) fn blurb(&self, id: SettingId) -> &'static [&'static str] {
        if id == SettingId::FgCamera {
            return match self.known(id) {
                Some(value::FG_CAMERA_PROJECTION) => &[
                    "Attention : Projection cache le mouvement de la caméra",
                    "à la génération d'images DLSS et peut flouter la route.",
                    "Gardez Réelle (par défaut) sauf pour dépanner.",
                ],
                _ => &[
                    "Données caméra envoyées à la génération d'images DLSS.",
                    "Réelle est la valeur par défaut recommandée : elle utilise",
                    "la caméra avec laquelle chaque image a été dessinée.",
                ],
            };
        }
        if id != SettingId::StreamlineFg {
            return &id.spec().blurb;
        }

        let backend = self
            .known(id)
            .and_then(|index| id.canon()?.tokens.get(usize::from(index)))
            .and_then(|token| FgBackend::from_token(token));
        match backend {
            Some(FgBackend::Off) => &["Désactive la génération d'images.", "Redémarrage requis pour appliquer."],
            Some(FgBackend::DlssStreamline) => &[
                "Skodar exécute la génération DLSS via NVIDIA Streamline.",
                "Nécessite RTX et les fichiers Streamline. Redémarrage requis.",
            ],
            Some(FgBackend::DlssNgx) => &[
                "Génération d'images NVIDIA DLSS directe, jusqu'à 2×.",
                "Nécessite RTX 40 ou 50. Redémarrage requis pour appliquer.",
            ],
            Some(FgBackend::Fsr) => &[
                "Génération d'images AMD sur GPU compatibles, jusqu'à 2×.",
                "Redémarrage requis pour appliquer.",
            ],
            Some(FgBackend::Xess) => &[
                "Génération d'images Intel. Intel Arc va jusqu'à 4×.",
                "Redémarrage requis pour appliquer.",
            ],
            Some(FgBackend::Mvfg) => &[
                "Génère des images à partir du mouvement du jeu, de 2× à 6×.",
                "RTX 40/50 sans Streamline. Redémarrage requis pour appliquer.",
            ],
            Some(FgBackend::Auto) | None => &id.spec().blurb,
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

pub const MAX_ROWS: usize = SETTING_COUNT;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rows {
    ids: [SettingId; MAX_ROWS],
    len: usize,
}

impl Rows {
    pub fn for_tab(tab: Tab, advanced: bool) -> Self {
        Self::for_view(tab, advanced, true)
    }

    /// The rows a tab lists, with the raw engine rows only while Raw Engine Tweaks is on.
    pub fn for_view(tab: Tab, advanced: bool, raw: bool) -> Self {
        let mut ids = [SettingId::Upscaler; MAX_ROWS];
        let mut len = 0;
        for s in &CATALOG {
            if s.home == tab && (advanced || !s.advanced) && s.id.listed() && (raw || !s.id.is_raw()) {
                ids[len] = s.id;
                len += 1;
            }
        }
        Self { ids, len }
    }

    /// Every listed row, on any tab and at any tier, that the shared search or the row's own label matches.
    pub fn search(query: &str, raw: bool) -> Self {
        use larp_settings_core::registry::{SearchHit, SurfaceFilter, search_settings};
        let hits = search_settings(query, raw, SurfaceFilter::F10);
        let wanted = query.trim().trim_start_matches('/').to_lowercase();
        let found = |id: SettingId| {
            id.canon().is_some_and(|canon| {
                hits.iter().any(|hit| match hit {
                    SearchHit::Setting(def) => def.section == canon.section && def.key == canon.key,
                    SearchHit::RawBlock(def) => canon.section == "raw_block" && def.key == canon.key,
                })
            })
        };
        let mut ids = [SettingId::Upscaler; MAX_ROWS];
        let mut len = 0;
        for s in &CATALOG {
            let labelled = !wanted.is_empty() && s.label.to_lowercase().contains(&wanted);
            let renodx = s.id.game_key().is_some_and(|key| {
                key.starts_with("hdr_") && matches!(wanted.as_str(), "renodx" | "lut" | "grade")
            });
            if s.id.listed() && (raw || !s.id.is_raw()) && (labelled || renodx || found(s.id)) {
                ids[len] = s.id;
                len += 1;
            }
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
            assert!(Rows::for_tab(Tab::Experimental, false).as_slice().contains(&id));
            let spec = id.spec();
            assert_eq!((spec.id, spec.control, spec.when), (id, Control::Toggle, when));
            assert_eq!(spec.options[spec.default as usize], "Désactivé");
            let canon = id.canon().unwrap();
            assert_eq!((canon.section, canon.key, canon.tokens), ("graphics", key, &["off", "on"][..]));
        }
    }

    #[test]
    fn no_tab_tier_or_search_offers_standalone_path_traced_gi() {
        let gi = |id: &SettingId| {
            let label = id.spec().label.to_lowercase().replace('-', " ");
            label.contains("gi path tracing") || id.canon().is_some_and(|canon| canon.key == "pt_gi_only")
        };
        for tab in Tab::ALL {
            for advanced in [false, true] {
                for raw in [false, true] {
                    let rows = Rows::for_view(tab, advanced, raw);
                    assert_eq!(rows.as_slice().iter().find(|id| gi(id)), None, "{tab:?}");
                }
            }
        }
        for query in ["gi path tracing autonome", "gi path tracing", "pt_gi_only", "autonome"] {
            for raw in [false, true] {
                assert_eq!(Rows::search(query, raw).as_slice().iter().find(|id| gi(id)), None, "{query}");
            }
        }
        assert!(Rows::search("autonome", false).as_slice().contains(&SettingId::StandaloneRtao));
    }

    #[test]
    fn path_tracing_is_an_experimental_choice_that_starts_off() {
        assert!(Rows::for_tab(Tab::Experimental, false).as_slice().contains(&SettingId::PathTracing));
        for advanced in [false, true] {
            assert!(!Rows::for_tab(Tab::Graphics, advanced).as_slice().contains(&SettingId::PathTracing));
        }
        let spec = &CATALOG[SettingId::PathTracing.index()];
        assert_eq!((spec.options[spec.default as usize], spec.when), ("Désactivé", When::Reset));
        for query in ["path", "tracing", "path_tracing"] {
            assert!(
                Rows::search(query, false)
                    .as_slice()
                    .contains(&SettingId::PathTracing),
                "query={query}"
            );
        }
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
    fn every_tab_has_rows_and_each_row_lives_on_one_tab() {
        for tab in Tab::ALL {
            // The achievements tab draws its own rows.
            if tab == Tab::Achievements {
                assert!(Rows::for_tab(tab, true).is_empty(), "{tab:?}");
                continue;
            }
            for advanced in [false, true] {
                let rows = Rows::for_tab(tab, advanced);
                assert!(!rows.is_empty(), "{tab:?} {advanced}");
                assert!(rows.len() <= MAX_ROWS, "{tab:?} {advanced}");
            }
        }
        let listed: usize = Tab::ALL.into_iter().map(|tab| Rows::for_tab(tab, true).len()).sum();
        assert_eq!(listed, SETTING_COUNT - UNLISTED.len());
        assert!(Rows::for_tab(Tab::Graphics, false).as_slice().contains(&SettingId::StreamlineFg));
        assert!(Rows::for_tab(Tab::Graphics, false).as_slice().contains(&SettingId::RtQuality));
        assert!(Rows::for_tab(Tab::Graphics, true).as_slice().contains(&SettingId::RrMode));
        assert!(!Rows::for_tab(Tab::Graphics, false).as_slice().contains(&SettingId::RrMode));
        assert_eq!(Tab::ALL.map(Tab::label), ["Graphismes", "Affichage et HDR", "Commandes", "Overlay et HUD", "Expérimental", "Succès"]);
    }

    #[test]
    fn the_new_live_rows_carry_their_choices_and_timing() {
        assert_eq!(SettingId::TextureDetail.spec().options, &["Complet", "1 niveau en moins", "2 niveaux en moins"]);
        assert_eq!(SettingId::TextureDetail.spec().when, When::Now);
        assert_eq!(SettingId::MotionBlur.spec().when, When::Reset);
        assert_eq!(SettingId::MotionBlur.spec().control, Control::Choice);
        assert_eq!(SettingId::RrMode.spec().options.len(), 6);
        assert_eq!(SettingId::RrMode.spec().home, Tab::Graphics);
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
        assert!(settings.blurb(id)[1].contains("sans Streamline"));
    }

    #[test]
    fn simple_mode_hides_only_advanced_rows() {
        let simple = Rows::for_tab(Tab::Graphics, false);
        let advanced = Rows::for_tab(Tab::Graphics, true);
        assert!(!simple.as_slice().contains(&SettingId::DlssPreset));
        assert!(advanced.as_slice().contains(&SettingId::DlssPreset));
        assert!(simple.as_slice().contains(&SettingId::StreamlineFg));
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
        assert_eq!((fov.control, fov.home, fov.default), (Control::Slider, Tab::Experimental, value::OFF));
        assert!(fov.label.contains("Expérimental"));
        assert_eq!((fov.options.len(), fov.options[0], fov.options[1], fov.options[61]), (62, "Désactivé", "60°", "120°"));
        assert_eq!(Settings::defaults().label(SettingId::FirstPersonFov), "Désactivé");
    }

    #[test]
    fn the_controller_chord_is_a_live_controls_toggle() {
        let spec = SettingId::PadChord.spec();
        assert_eq!(spec.label, "Combinaison manette du menu");
        assert_eq!((spec.home, spec.when, spec.control), (Tab::OverlayHud, When::Now, Control::Toggle));
        assert!(Rows::for_tab(Tab::OverlayHud, false).as_slice().contains(&SettingId::PadChord));
        assert!(spec.blurb[0].contains("F10") && spec.blurb[1].contains("Start+Select"));
    }

    #[test]
    fn badges_never_promise_instant_apply_for_reset_or_start() {
        assert_eq!(When::Now.badge(), "En direct");
        assert_eq!(When::Reset.badge(), "Réinitialise l'image");
        assert_eq!(When::Start.badge(), "Redémarrage requis");
        assert_eq!(SettingId::StreamlineFg.spec().when, When::Start);
        assert_eq!(SettingId::RtQuality.spec().when, When::Reset);
        assert_eq!(SettingId::PathTracing.spec().when, When::Reset);
        assert_eq!(SettingId::FrameWarp.spec().when, When::Start);
        assert_eq!(SettingId::DlssNr.spec().when, When::Start);
        assert!(Rows::for_tab(Tab::Graphics, true).as_slice().contains(&SettingId::FrameWarp));
        assert!(!Rows::for_tab(Tab::Graphics, false).as_slice().contains(&SettingId::FrameWarp));
    }

    #[test]
    fn hidden_settings_stay_out_of_tabs_and_search() {
        let hidden = [SettingId::DlssNr];
        assert_eq!(UNLISTED, hidden);
        for tab in Tab::ALL {
            for advanced in [false, true] {
                let expected: Vec<SettingId> = CATALOG
                    .iter()
                    .filter(|s| s.home == tab)
                    .filter(|s| advanced || !s.advanced)
                    .map(|s| s.id)
                    .filter(|id| !hidden.contains(id))
                    .collect();
                assert_eq!(Rows::for_tab(tab, advanced).as_slice(), expected.as_slice(), "{tab:?} {advanced}");
            }
        }
        assert!(SettingId::ALL.into_iter().filter(|&id| !id.listed()).eq(hidden));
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
    fn fg_camera_defaults_to_real_and_its_blurb_warns_on_projection() {
        let base = Settings::defaults();
        assert_eq!(base.get(SettingId::FgCamera), value::FG_CAMERA_REAL);
        let real = base.blurb(SettingId::FgCamera).join(" ");
        assert!(real.contains("par défaut recommandée"), "{real}");
        assert!(!real.contains("Attention :"), "{real}");

        let proj = base.with(SettingId::FgCamera, value::FG_CAMERA_PROJECTION).blurb(SettingId::FgCamera).join(" ");
        assert!(proj.starts_with("Attention : Projection"), "{proj}");
        assert!(proj.contains("Réelle (par défaut)"), "{proj}");
    }

}
