//! What the Réglages screen says: the groups a player navigates, a French
//! title and one line of help for every setting of the shared registry,
//! and French labels for the tokens the file stores. The registry stays
//! the single source of keys, kinds and defaults; nothing here is written
//! to `lmb.toml`.
use egui_phosphor::regular as ph;
use larp_settings_core::registry::SettingId as S;

pub struct Group {
    pub icon: &'static str,
    pub name: &'static str,
    pub blurb: &'static str,
    pub ids: &'static [S],
}

/// The navigation, in the order shown. A setting of the registry that is in
/// no group lands in the last one, so nothing can go missing.
pub const GROUPS: &[Group] = &[
    Group {
        icon: ph::IMAGE,
        name: "Image",
        blurb: "Upscaling, netteté, textures : ce qui fait la finesse de l'image.",
        ids: &[
            S::Upscaler,
            S::UpscalerMode,
            S::DlssPreset,
            S::ScalingMode,
            S::Taa,
            S::Sharpening,
            S::SharpenMode,
            S::TextureDetail,
            S::TextureBias,
            S::Aniso16,
            S::Gamma,
        ],
    },
    Group {
        icon: ph::FAST_FORWARD,
        name: "Fluidité et latence",
        blurb: "Génération d'images et réduction de la latence.",
        ids: &[
            S::FgMultiplier,
            S::FgBackend,
            S::FgCamera,
            S::LatencyMode,
            S::FrameWarpWithFg,
            S::MfgUnlocker,
            S::Sm86Fg,
            S::Sm86FgEngine,
            S::Sm86FgHud,
        ],
    },
    Group {
        icon: ph::SPARKLE,
        name: "Ray tracing",
        blurb: "Reflets, éclairage global et débruitage par ray tracing.",
        ids: &[
            S::RtUltra,
            S::RayReconstruction,
            S::RrMode,
            S::ReflectionQuality,
            S::RtGiUltra,
            S::PathTracing,
        ],
    },
    Group {
        icon: ph::SUN,
        name: "Ombres et distance",
        blurb: "Qualité des ombres, de l'eau, des volumes et distance d'affichage.",
        ids: &[
            S::DirectionalShadowQuality,
            S::SunShadowSharpness,
            S::LocalShadowQuality,
            S::SoftShadows,
            S::HairTileShadows,
            S::TreeTessellation,
            S::VolumetricsQuality,
            S::WaterQuality,
            S::ViewDistance,
            S::LodScale,
        ],
    },
    Group {
        icon: ph::DROP,
        name: "Effets",
        blurb: "Flou de mouvement, profondeur de champ, vignettage et correctifs météo.",
        ids: &[
            S::MotionBlur,
            S::MotionBlurScale,
            S::MotionBlurLimit,
            S::DepthOfField,
            S::Vignette,
            S::AimVignette,
            S::Heatwave,
            S::WeatherFix,
            S::RainFix,
            S::WaterDisturberOrder,
        ],
    },
    Group {
        icon: ph::MONITOR,
        name: "Écran",
        blurb: "Résolution, fenêtre, synchronisation et limite d'images.",
        ids: &[
            S::Resolution,
            S::WindowMode,
            S::Monitor,
            S::FrameRate,
            S::FramePacing,
            S::Vsync,
            S::NoTearing,
            S::SyncInterval,
            S::BackgroundFps,
            S::UiHalf,
        ],
    },
    Group {
        icon: ph::SUN_DIM,
        name: "HDR",
        blurb: "Sortie HDR et son rendu : luminance de pointe, blanc de référence.",
        ids: &[
            S::Hdr,
            S::HdrAuto,
            S::HdrTonemap,
            S::HdrPeakNits,
            S::HdrPaperWhite,
            S::HdrBrightness,
        ],
    },
    Group {
        icon: ph::GAME_CONTROLLER,
        name: "Commandes",
        blurb: "Clavier, souris, manette et vue à la première personne.",
        ids: &[
            S::KbmEnabled,
            S::ControlPreset,
            S::KeyboardDriving,
            S::MixedInput,
            S::Prompts,
            S::FirstPerson,
            S::PadFirstPerson,
            S::FirstPersonFov,
        ],
    },
    Group {
        icon: ph::VIBRATE,
        name: "DualSense",
        blurb: "Retour haptique, gâchettes adaptatives, haut-parleur et barre lumineuse.",
        ids: &[
            S::DsPs5Feel,
            S::DsHaptics,
            S::DsHapticsGain,
            S::DsTriggers,
            S::DsTriggerStrength,
            S::DsTriggerRumble,
            S::DsSpeaker,
            S::DsSpeakerGain,
            S::DsPoliceRadio,
            S::DsLightbar,
            S::DsTouchpadMap,
        ],
    },
    Group {
        icon: ph::SQUARES_FOUR,
        name: "Overlay en jeu",
        blurb: "Le HUD F9, le menu F10, les notifications et les succès.",
        ids: &[
            S::PerfOverlay,
            S::PanelCorner,
            S::HudSpecs,
            S::ShaderToast,
            S::BootHint,
            S::PadChord,
            S::ReduceMotion,
            S::AchievementsEnabled,
        ],
    },
    Group {
        icon: ph::MEMORY,
        name: "Mémoire et shaders",
        blurb: "Budgets vidéo, préchauffage des shaders et compilation.",
        ids: &[
            S::PrewarmTier,
            S::CompileSpeed,
            S::ShaderReplace,
            S::VramLimit,
            S::CardBudget,
            S::StreamBudget,
            S::LowMemory,
        ],
    },
    Group {
        icon: ph::FLASK,
        name: "Démarrage et labo",
        blurb: "Profil console, vidéos d'intro, Discord et fonctions expérimentales.",
        ids: &[
            S::Console,
            S::Movies,
            S::DiscordPresence,
            S::DlssNr,
            S::DlssNrBuild,
            S::DlssNrIntensity,
            S::DlssNrStructure,
            S::DlssNrTone,
            S::DlssNrSkin,
            S::LegacyAudioClamp,
        ],
    },
];

/// Settings `lmb.toml` still carries but that no longer do anything: the old
/// F10 menu and the old F9 counter are gone, so there is no style to pick.
/// The screen never shows them (a setting in no group would otherwise land in
/// the last one).
pub const RETIRED: &[S] = &[S::OverlayStyle, S::PerfOverlayStyle];

/// The French title and one line of help of a setting.
pub fn text(id: S) -> (&'static str, &'static str) {
    match id {
        S::GraphicsPreset => ("Preset graphique", "Choisi depuis l'accueil."),
        S::Upscaler => (
            "Upscaler",
            "La technique qui agrandit l'image rendue. DLSS sur NVIDIA, FSR ou XeSS ailleurs.",
        ),
        S::UpscalerMode => (
            "Qualité d'upscaling",
            "Plus la qualité est haute, plus la résolution de rendu est proche de l'écran.",
        ),
        S::DlssPreset => (
            "Modèle DLSS",
            "Le réseau de DLSS. Par défaut laisse le pilote choisir.",
        ),
        S::ScalingMode => (
            "Échelle de rendu du jeu",
            "La résolution interne du jeu avant upscaling. Par défaut suit le preset console.",
        ),
        S::Taa => (
            "Anti-crénelage temporel",
            "Le TAA du jeu. Par défaut suit le preset console.",
        ),
        S::Sharpening => (
            "Netteté",
            "Accentue les contours après upscaling. 0 désactive.",
        ),
        S::SharpenMode => ("Méthode de netteté", "CAS d'AMD ou NIS de NVIDIA."),
        S::TextureDetail => (
            "Détail des textures",
            "Baisser d'un cran libère de la mémoire vidéo.",
        ),
        S::TextureBias => (
            "Biais de détail des textures",
            "Négatif rend les textures plus nettes de loin. Auto suit l'upscaler.",
        ),
        S::Aniso16 => (
            "Filtrage anisotrope 16x",
            "Textures nettes vues de biais, pour un coût négligeable.",
        ),
        S::Gamma => (
            "Gamma",
            "La courbe de luminosité du jeu. 15 est la valeur d'origine.",
        ),
        S::FgMultiplier => (
            "Génération d'images",
            "Images générées entre deux images réelles. Désactivé mesure les vraies performances.",
        ),
        S::FgBackend => (
            "Moteur de génération",
            "Qui génère les images. Auto prend le meilleur disponible pour la carte.",
        ),
        S::FgCamera => (
            "Caméra pour la génération",
            "Réelle lit la caméra du jeu ; Projection l'estime à partir de l'image.",
        ),
        S::LatencyMode => (
            "Réduction de latence",
            "Reflex réduit le délai entre la souris et l'écran. Boost force la carte à plein régime.",
        ),
        S::FrameWarpWithFg => (
            "Frame Warp avec génération",
            "Autorise Frame Warp en même temps que la génération d'images.",
        ),
        S::MfgUnlocker => (
            "Déblocage MFG",
            "Permet la génération multiple sur les cartes qui ne l'annoncent pas.",
        ),
        S::Sm86Fg => (
            "Génération RTX 30",
            "Génération d'images sur les cartes RTX 30, par XeSS ou DLSS.",
        ),
        S::Sm86FgEngine => (
            "Moteur RTX 30",
            "La technique utilisée pour la génération sur RTX 30.",
        ),
        S::Sm86FgHud => (
            "HUD de debug RTX 30",
            "Affiche les compteurs internes de la génération RTX 30.",
        ),
        S::RtUltra => (
            "Qualité du ray tracing",
            "Le mode RT du portage. Auto choisit selon la carte ; RR passe par Ray Reconstruction.",
        ),
        S::RayReconstruction => (
            "Ray Reconstruction",
            "Le débruiteur IA de NVIDIA pour le ray tracing. Reflets et ombres plus propres.",
        ),
        S::RrMode => (
            "Qualité de Ray Reconstruction",
            "La résolution de travail du débruiteur. Par défaut suit l'upscaler.",
        ),
        S::ReflectionQuality => (
            "Qualité des reflets",
            "Résolution et portée des reflets. Par défaut suit le preset console.",
        ),
        S::RtGiUltra => (
            "Éclairage global ultra",
            "Plus de rayons pour l'éclairage indirect. Coûteux.",
        ),
        S::PathTracing => (
            "Path tracing",
            "Éclairage complet par lancer de rayons. Léger garde une partie du rendu classique.",
        ),
        S::DirectionalShadowQuality => (
            "Ombres du soleil",
            "Résolution des ombres portées par le soleil et la lune.",
        ),
        S::SunShadowSharpness => (
            "Netteté des ombres du soleil",
            "Plus haut, plus les bords d'ombre sont nets. 100 est la valeur d'origine.",
        ),
        S::LocalShadowQuality => (
            "Ombres des lumières",
            "Résolution des ombres des lampes, phares et enseignes.",
        ),
        S::SoftShadows => (
            "Ombres douces",
            "Adoucit les bords d'ombre selon la distance.",
        ),
        S::HairTileShadows => (
            "Ombres des cheveux",
            "Les cheveux projettent leur propre ombre.",
        ),
        S::TreeTessellation => (
            "Tessellation des arbres",
            "Troncs et branches plus détaillés de près.",
        ),
        S::VolumetricsQuality => (
            "Brouillard et lumière volumétrique",
            "Qualité des rais de lumière et du brouillard.",
        ),
        S::WaterQuality => ("Qualité de l'eau", "Vagues, réfraction et écume."),
        S::ViewDistance => (
            "Distance d'affichage",
            "Multiplie la distance à laquelle le monde se charge.",
        ),
        S::LodScale => (
            "Distance de détail des objets",
            "À quelle distance les objets passent en version détaillée.",
        ),
        S::MotionBlur => (
            "Flou de mouvement",
            "Flou des objets rapides et de la caméra.",
        ),
        S::MotionBlurScale => (
            "Intensité du flou",
            "Force du flou de mouvement. 1 est la valeur d'origine.",
        ),
        S::MotionBlurLimit => (
            "Limite du flou",
            "Longueur maximale des traînées, en pixels.",
        ),
        S::DepthOfField => (
            "Profondeur de champ",
            "Flou d'arrière-plan en cinématique et en visée.",
        ),
        S::Vignette => ("Vignettage", "Assombrit les bords de l'écran."),
        S::AimVignette => ("Vignettage en visée", "Assombrit les bords quand on vise."),
        S::Heatwave => (
            "Ondes de chaleur",
            "Distorsion de l'air au-dessus des routes chaudes.",
        ),
        S::WeatherFix => (
            "Correctif météo",
            "Corrige les transitions de météo du portage.",
        ),
        S::RainFix => (
            "Correctif pluie",
            "Corrige les reflets et gouttes sous la pluie.",
        ),
        S::WaterDisturberOrder => (
            "Ordre des remous",
            "Corrige l'ordre de rendu des remous dans l'eau.",
        ),
        S::Resolution => (
            "Résolution",
            "La taille de l'image envoyée à l'écran. Comme l'écran prend sa résolution native.",
        ),
        S::WindowMode => (
            "Mode de fenêtre",
            "Sans bord garde l'alt-tab instantané ; Plein écran prend l'écran en exclusif.",
        ),
        S::Monitor => (
            "Écran",
            "Sur quel écran le jeu s'ouvre : « primary » ou le nom d'un écran.",
        ),
        S::FrameRate => (
            "Limite d'images par seconde",
            "0 ne limite pas. Une limite sous le taux de l'écran lisse les à-coups.",
        ),
        S::FramePacing => (
            "Rythme des images",
            "Auto VRR laisse l'écran à taux variable mener la cadence.",
        ),
        S::Vsync => (
            "Synchronisation verticale",
            "Attend l'écran pour éviter les déchirures, au prix de latence.",
        ),
        S::NoTearing => (
            "Empêcher les déchirures",
            "Interdit l'affichage déchiré même sans VSync.",
        ),
        S::SyncInterval => (
            "Intervalle de synchronisation",
            "Nombre de rafraîchissements par image. 0 laisse faire.",
        ),
        S::BackgroundFps => (
            "Images par seconde en arrière-plan",
            "Cadence quand la fenêtre n'a pas le focus. 0 ne limite pas.",
        ),
        S::UiHalf => (
            "Résolution de l'interface",
            "Désactivé rend le HUD du jeu à pleine résolution.",
        ),
        S::Hdr => (
            "Sortie HDR",
            "Envoie une image HDR à l'écran. L'écran doit être en HDR dans Windows.",
        ),
        S::HdrAuto => (
            "Détection automatique du HDR",
            "Active le HDR si Windows le signale sur l'écran du jeu.",
        ),
        S::HdrTonemap => (
            "Rendu HDR",
            "La courbe qui adapte l'image au HDR. Jeu d'origine garde celle du jeu.",
        ),
        S::HdrPeakNits => (
            "Luminance de pointe",
            "Le blanc le plus lumineux de l'écran, en nits. 0 lit la valeur de l'écran.",
        ),
        S::HdrPaperWhite => (
            "Blanc de référence",
            "Luminance de l'interface et du blanc courant, en nits. 203 est la norme.",
        ),
        S::HdrBrightness => ("Luminosité HDR", "Multiplie la luminosité générale en HDR."),
        S::KbmEnabled => (
            "Clavier et souris",
            "Le portage lit le clavier et la souris. Désactivé laisse la manette seule.",
        ),
        S::ControlPreset => (
            "Disposition clavier",
            "Un jeu de touches prêt. Personnalisé garde vos touches.",
        ),
        S::KeyboardDriving => (
            "Conduite au clavier",
            "Direction progressive au clavier en voiture.",
        ),
        S::MixedInput => (
            "Entrées mixtes",
            "Clavier, souris et manette en même temps sans bascule.",
        ),
        S::Prompts => (
            "Icônes des touches",
            "Quelle famille d'icônes le jeu affiche dans ses invites.",
        ),
        S::FirstPerson => (
            "Première personne",
            "Vue à la première personne à pied et en voiture.",
        ),
        S::PadFirstPerson => (
            "Raccourci première personne",
            "Le geste manette qui bascule la vue.",
        ),
        S::FirstPersonFov => (
            "Champ de vision à la première personne",
            "En degrés. 0 garde celui du jeu.",
        ),
        S::DsPs5Feel => (
            "Comportement PS5",
            "Reproduit les sensations de la version PS5 sur une DualSense.",
        ),
        S::DsHaptics => ("Retour haptique", "Vibrations fines de la DualSense."),
        S::DsHapticsGain => (
            "Force du retour haptique",
            "En décibels autour de la valeur d'origine.",
        ),
        S::DsTriggers => (
            "Gâchettes adaptatives",
            "Résistance des gâchettes selon l'arme ou le véhicule.",
        ),
        S::DsTriggerStrength => (
            "Force des gâchettes",
            "Pourcentage de la résistance d'origine.",
        ),
        S::DsTriggerRumble => (
            "Vibration des gâchettes",
            "Les gâchettes vibrent en plus de résister.",
        ),
        S::DsSpeaker => (
            "Haut-parleur de la manette",
            "Sons joués par la manette : radio, téléphone, sirènes.",
        ),
        S::DsSpeakerGain => (
            "Volume du haut-parleur",
            "En décibels autour de la valeur d'origine.",
        ),
        S::DsPoliceRadio => (
            "Radio de police",
            "La radio de police passe par la manette.",
        ),
        S::DsLightbar => (
            "Barre lumineuse",
            "La barre suit l'état du jeu : étoiles de recherche, santé.",
        ),
        S::DsTouchpadMap => ("Pavé tactile", "Le pavé tactile ouvre la carte."),
        S::PerfOverlay => (
            "HUD de performance",
            "Le compteur F9 : compact, détaillé ou rien.",
        ),
        S::PerfOverlayStyle => (
            "Style du HUD",
            "Sans effet : le compteur F9 n'a plus qu'un style.",
        ),
        S::PanelCorner => ("Coin du HUD", "Où le compteur F9 se place à l'écran."),
        S::HudSpecs => (
            "Matériel dans le HUD",
            "Affiche la carte et le processeur dans le compteur.",
        ),
        S::OverlayStyle => (
            "Style du menu F10",
            "Sans effet : F10 n'ouvre plus que le panneau 7th.",
        ),
        S::ShaderToast => (
            "Notification des shaders",
            "Une bulle quand des shaders se compilent en jeu.",
        ),
        S::BootHint => ("Rappel des raccourcis", "Un rappel F9 / F10 au démarrage."),
        S::PadChord => (
            "Raccourci manette du menu",
            "Ouvrir le menu F10 avec une combinaison de boutons.",
        ),
        S::ReduceMotion => (
            "Réduire les animations",
            "Moins de transitions dans le menu et le HUD.",
        ),
        S::AchievementsEnabled => ("Succès", "Suit et affiche les succès du jeu."),
        S::PrewarmTier => (
            "Préchauffage des shaders",
            "Combien de shaders compiler au lancement. Intelligent suit votre matériel.",
        ),
        S::CompileSpeed => (
            "Vitesse de compilation",
            "Combien de cœurs compilent les shaders. Auto s'adapte.",
        ),
        S::ShaderReplace => (
            "Shaders de remplacement",
            "Les shaders corrigés du portage. Auto les prend quand ils existent.",
        ),
        S::VramLimit => (
            "Plafond de mémoire vidéo",
            "Pourcentage de la carte que le jeu peut remplir. Désactivé laisse faire.",
        ),
        S::CardBudget => (
            "Budget vidéo",
            "Mémoire vidéo réservée au jeu, en Mo. 0 calcule automatiquement.",
        ),
        S::StreamBudget => (
            "Budget de streaming",
            "Mémoire pour le streaming des textures, en Mo. 0 calcule automatiquement.",
        ),
        S::LowMemory => (
            "Mode mémoire réduite",
            "Réduit l'empreinte pour les machines à 8 Go de RAM ou de VRAM.",
        ),
        S::Console => (
            "Profil console",
            "La version du jeu que le portage imite. Series X est la plus riche.",
        ),
        S::Movies => (
            "Vidéos au lancement",
            "Quelles vidéos passent avant le menu.",
        ),
        S::DlssNr => (
            "DLSS 5 Neural Rendering",
            "Le rendu neuronal de NVIDIA. Expérimental, prévu pour les cartes RTX 50.",
        ),
        S::DlssNrBuild => (
            "Modèle DLSS 5",
            "Précision du modèle : FP8 est plus rapide, FP16 plus fidèle.",
        ),
        S::DlssNrIntensity => ("Intensité NR", "Force générale du rendu neuronal."),
        S::DlssNrStructure => ("Structure NR", "Fidélité des formes et contours."),
        S::DlssNrTone => ("Tons NR", "Équilibre des couleurs et de la lumière."),
        S::DlssNrSkin => ("Peau NR", "Rendu des visages et de la peau."),
        S::LegacyAudioClamp => (
            "Audio : limite héritée",
            "Rétablit l'ancien plafond du volume. Pour les sorties qui saturent.",
        ),
        S::DiscordPresence => (
            "Présence Discord",
            "Montre sur ton profil Discord que tu joues à 7th, sans aucun nom.",
        ),
        S::CheckUpdates => ("Mises à jour", "Vérifie les mises à jour au démarrage."),
        S::UpdateChannel => ("Canal de mise à jour", "Stable ou expérimental."),
        #[allow(unreachable_patterns)]
        _ => ("", ""),
    }
}

/// The French label of a token the file stores; the token itself when it
/// has none (numbers, resolutions, model letters).
pub fn choice_label(token: &str) -> String {
    let label = match token {
        "off" => "Désactivé",
        "on" => "Activé",
        "auto" => "Auto",
        "default" => "Par défaut",
        "native" => "Natif",
        "ultra-quality" => "Ultra qualité",
        "quality" => "Qualité",
        "balanced" => "Équilibré",
        "perf" => "Performance",
        "ultra-perf" => "Ultra perf",
        "low" => "Bas",
        "medium" => "Moyen",
        "high" => "Élevé",
        "ultra" => "Ultra",
        "max" => "Maximum",
        "full" => "Complet",
        "smart" => "Intelligent",
        "essential" => "Essentiel",
        "fast" => "Rapide",
        "custom" => "Personnalisé",
        "classic" => "Classique",
        "modern" => "Moderne",
        "mini" => "Compact",
        "crisp" => "Net",
        "raw" => "Brut",
        "rr" => "Ray Reconstruction",
        "lite" => "Léger",
        "vanilla" => "Jeu d'origine",
        "match_monitor" => "Comme l'écran",
        "borderless" => "Sans bord",
        "fullscreen" => "Plein écran",
        "windowed" => "Fenêtré",
        "manual" => "Manuel",
        "auto_vrr" => "Auto VRR",
        "intro" => "Intro seulement",
        "all" => "Toutes",
        "projection" => "Projection",
        "real" => "Réelle",
        "reflex" => "Reflex",
        "reflex_boost" => "Reflex Boost",
        "frame_warp" => "Frame Warp",
        "nis" => "NIS",
        "cas" => "CAS",
        "1 level down" => "Un cran en dessous",
        "2 levels down" => "Deux crans en dessous",
        "keys" => "Touches clavier",
        "xbox" => "Xbox",
        "playstation" => "PlayStation",
        "steam" => "Steam",
        "vodka" => "VODKA",
        "square_dpad_down" => "Carré + bas",
        "stick_clicks" => "Clics des sticks",
        "steam_grip" => "Grip Steam",
        "top-left" => "Haut gauche",
        "top-center" => "Haut centre",
        "top-right" => "Haut droite",
        "bottom-left" => "Bas gauche",
        "bottom-right" => "Bas droite",
        "series-x" => "Series X",
        "series-s" => "Series S",
        "dlss" => "DLSS",
        "fsr" => "FSR",
        "xess" => "XeSS",
        "dittosr" => "DittoSR",
        "dlss_streamline" => "DLSS (Streamline)",
        "dlss_ngx" => "DLSS (NGX)",
        "mvfg" => "MVFG",
        "fp8" => "FP8",
        "fp16" => "FP16",
        "renodrt" => "RenoDRT",
        "renodx" => "RenoDX",
        "psychov" => "PsychoVisual",
        "aces" => "ACES",
        "dice" => "DICE",
        "reinhard" => "Reinhard",
        "2x" => "2x",
        "3x" => "3x",
        "4x" => "4x",
        "5x" => "5x",
        "6x" => "6x",
        "j" | "k" | "l" | "m" => return token.to_uppercase(),
        other => return other.to_string(),
    };
    label.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use larp_settings_core::registry::REGISTRY;

    #[test]
    fn every_setting_has_a_title_and_sits_in_one_group_at_most() {
        for d in REGISTRY.iter() {
            let (title, blurb) = text(d.id);
            assert!(!title.is_empty(), "{:?} has no title", d.id);
            assert!(!blurb.is_empty(), "{:?} has no help line", d.id);
            let hits = GROUPS.iter().filter(|g| g.ids.contains(&d.id)).count();
            assert!(hits <= 1, "{:?} is in {hits} groups", d.id);
        }
    }

    #[test]
    fn no_group_names_a_setting_twice() {
        for g in GROUPS {
            for (i, id) in g.ids.iter().enumerate() {
                assert!(!g.ids[..i].contains(id), "{} lists {id:?} twice", g.name);
            }
        }
    }
}
