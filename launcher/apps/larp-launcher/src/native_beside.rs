//! The converted game beside the hosted engine: `bin\7th-natif.exe` (`larp.exe` as `larp-convert` writes it; nothing in
//! it reads its own name), `larp_hal.dll` and `larp_runtime.dll`,
//! made from the player's own copy of the game. A hosted install starts it in place of `7th.exe` when it is whole and
//! made from the game that is installed; `7th.exe` stays for everything else and as the way back
//! (`[launcher] native = "off"` in `lmb.toml`, or no `larp-manifest.json`).
//!
//! A release has none of these files, only what makes them: the converter, its tables and our two libraries in
//! `bin\native-tools`. The first start converts the game of this PC, about half a minute ([`renew`]).

use super::*;
use crate::native_setup::{ProcessRunner, Tool, ToolCommand, ToolRunner, ToolStream};
use larp_settings_core::toml::LmbDoc;
use std::sync::atomic::AtomicBool;

pub const EXE: &str = "7th-natif.exe";
const MANIFEST: &str = "larp-manifest.json";
/// Each file here, and its name in the manifest.
const PARTS: [(&str, &str); 3] =
    [(EXE, "larp.exe"), ("larp_hal.dll", "larp_hal.dll"), ("larp_runtime.dll", "larp_runtime.dll")];
/// `[launcher]` key.
pub const KEY: &str = "native";
/// What makes the converted game: `larp-convert.exe`, `scarlett-gut.exe`, their tables, `larp_hal.dll` and
/// `larp_runtime.dll`.
pub const TOOLS: &str = "bin/native-tools";
pub const RUNTIME: &str = "bin/native-tools/larp_runtime.dll";
const CONVERTER: &str = "larp-convert.exe";
/// Our runtime and the game that the converter refused, or that never ran well here, so that a start does not try them
/// again.
const REFUSED: &str = "logs/native-refused.json";
/// It ended a game without a fault once: from then on a crash is a crash, not an engine that does not work here.
const WORKED: &str = "logs/native-worked";
const STAGING: &str = "bin/.native-new";
const FLAGS: [&str; 8] =
    ["--direct-boot", "--readonly-text", "--rehost-http", "--rehost-bink", "--tls-mode", "keep-index0", "--skip-shaders", "--skip-textures"];
/// The phase of `logs/prewarm-progress.json` while the game is converted.
pub const PHASE: &str = "native_engine";
/// Its shaders and pipelines are not the hosted engine's.
pub const CACHE: &str = "cache-native";

pub struct Beside {
    exe: PathBuf,
    image: fs::File,
    hash: String,
}

pub fn wanted(doc: &LmbDoc) -> bool {
    let text = doc.get("launcher", KEY).and_then(|v| v.scalar_text()).unwrap_or_default();
    !["off", "false", "0", "no"].iter().any(|off| text.trim().eq_ignore_ascii_case(off))
}

fn settings(root: &Path) -> LmbDoc {
    LmbDoc::parse(&fs::read_to_string(root.join("lmb.toml")).unwrap_or_default())
}

fn has_tools(root: &Path) -> bool {
    root.join(TOOLS).join(CONVERTER).is_file() && root.join(RUNTIME).is_file()
}

/// Whether this install has the native engine, made or to be made.
pub fn offered(root: &Path) -> bool {
    root.join("bin").join(MANIFEST).is_file() || has_tools(root)
}

/// Whether a start will try the converted game: cheap, nothing is hashed.
pub fn expected(root: &Path) -> bool {
    (root.join("bin").join(MANIFEST).is_file() || (has_tools(root) && !root.join(REFUSED).is_file())) && wanted(&settings(root))
}

/// The file that says which native engine this is.
pub fn library(root: &Path) -> PathBuf {
    let made = root.join("bin/larp_runtime.dll");
    if has_tools(root) { root.join(RUNTIME) } else { made }
}

/// It was put aside on this PC: `7th.exe` starts although the native engine is wanted.
pub fn refused(root: &Path) -> bool {
    root.join(REFUSED).is_file() && !root.join("bin").join(MANIFEST).is_file()
}

/// The native engine's game ended with `code`. One that fails before it ever ended well gives its place back to
/// `7th.exe`. True: that has just happened.
pub fn ended(root: &Path, code: i32) -> Result<bool> {
    if code == 0 {
        fs::write(root.join(WORKED), "")?;
        return Ok(false);
    }
    if root.join(WORKED).is_file() || !has_tools(root) {
        return Ok(false);
    }
    let manifest: serde_json::Value = serde_json::from_slice(&fs::read(root.join("bin").join(MANIFEST))?)?;
    retire(root)?;
    let key = key(manifest["input_sha256"]["title_exe"].as_str(), manifest["output_sha256"]["larp_runtime.dll"].as_str());
    atomic(&root.join(REFUSED), &serde_json::to_vec_pretty(&key)?)?;
    Ok(true)
}

fn key(title: Option<&str>, runtime: Option<&str>) -> serde_json::Value {
    serde_json::json!({ "title": title, "runtime": runtime })
}

/// The player turned it on again: a game refused before is tried once more.
pub fn retry(root: &Path) {
    let _ = fs::remove_file(root.join(REFUSED));
}

/// Converts the game of this PC where the converted one is missing or is not of our library or of this game. `step`
/// gets the converter's own steps. False: nothing to do, or refused before.
pub fn renew(root: &Path, step: &mut dyn FnMut(u32, u32)) -> Result<bool> {
    if !has_tools(root) || !wanted(&settings(root)) {
        return Ok(false);
    }
    // Our library is tried on Windows alone.
    #[cfg(windows)]
    if nv_heap::is_running_under_wine() {
        return Ok(false);
    }
    let title = discover::game_to_launch(root, &discover::steam_roots(), &discover::xbox_roots())?;
    renew_with(root, &title, &ProcessRunner, step)
}

fn renew_with(root: &Path, title: &Path, runner: &dyn ToolRunner, step: &mut dyn FnMut(u32, u32)) -> Result<bool> {
    let (bin, tools) = (root.join("bin"), root.join(TOOLS));
    let sha = |path: PathBuf| std::thread::spawn(move || mods::sha256_file_hex(&path));
    let ours = [title.to_owned(), root.join(RUNTIME), tools.join("larp_hal.dll")].map(sha);
    let [game, runtime, hal] = ours.map(|job| job.join().unwrap_or_else(|_| Err(anyhow::anyhow!("a file could not be read"))));
    let (game, runtime, hal) = (game?, runtime?, hal?);
    let made_of = |dir: &Path| -> Option<serde_json::Value> {
        let manifest: serde_json::Value = serde_json::from_slice(&fs::read(dir.join(MANIFEST)).ok()?).ok()?;
        let is = |section: &str, name: &str, hash: &str| manifest[section][name].as_str().is_some_and(|h| h.eq_ignore_ascii_case(hash));
        (is("input_sha256", "title_exe", &game) && is("output_sha256", "larp_runtime.dll", &runtime) && is("output_sha256", "larp_hal.dll", &hal))
            .then_some(manifest)
    };
    if made_of(&bin).is_some() && PARTS.iter().all(|(file, _)| bin.join(file).is_file()) {
        return Ok(false);
    }
    let key = key(Some(&game), Some(&runtime));
    if fs::read(root.join(REFUSED)).ok().and_then(|raw| serde_json::from_slice::<serde_json::Value>(&raw).ok()) == Some(key.clone()) {
        return Ok(false);
    }
    launch::ensure_idle(root)?;
    let staging = inside(root, Path::new(STAGING))?;
    let clear = || if staging.is_dir() { fs::remove_dir_all(&staging) } else { Ok(()) };
    clear().context("what an earlier conversion left could not be removed")?;
    fs::create_dir_all(&staging)?;
    let out = staging.join("out");
    let result = (|| {
        let mut args: Vec<std::ffi::OsString> = std::iter::once("convert").chain(FLAGS).map(Into::into).collect();
        let library = root.join(RUNTIME);
        for (flag, path) in [
            ("--game-dir", title.parent().context("game folder")?),
            ("--title-exe", title),
            ("--tools-dir", &tools),
            ("--out-dir", &out),
            ("--runtime-dll", &library),
        ] {
            args.extend([flag.into(), path.as_os_str().to_owned()]);
        }
        let command = ToolCommand { tool: Tool::Converter, program: tools.join(CONVERTER), args, working_dir: root.to_owned() };
        let mut said = Vec::new();
        let exit = runner.run(&command, &AtomicBool::new(false), &mut |stream, line| {
            let count = line.strip_prefix('[').and_then(|l| l.split_once(']')).and_then(|(n, _)| n.split_once('/'));
            if let Some((Ok(done), Ok(total))) = count.map(|(done, total)| (done.parse::<u32>(), total.parse::<u32>())) {
                step(done.saturating_sub(1), total);
            }
            if stream == ToolStream::Stderr && !line.trim().is_empty() {
                said.push(line.trim().to_owned());
            }
        })?;
        if !exit.success() {
            fs::create_dir_all(root.join("logs"))?;
            atomic(&root.join(REFUSED), &serde_json::to_vec_pretty(&key)?)?;
            bail!("the converter refused this copy of the game: {}", said.join(" | "));
        }
        ensure!(made_of(&out).is_some(), "the converted game is not of this game and this version");
        // The manifest goes first and comes back last: what is between is never started.
        retire(root)?;
        for (file, name) in PARTS {
            fs::rename(out.join(name), bin.join(file)).with_context(|| format!("{file} could not be put in place"))?;
        }
        fs::rename(out.join(MANIFEST), bin.join(MANIFEST))?;
        Ok(true)
    })();
    let _ = clear();
    result
}

/// After an update put another `7th.exe` in place: the converted game is of the engine before it, and would go on
/// starting in its place. Without its manifest it is left alone.
pub fn retire(root: &Path) -> Result<()> {
    retry(root);
    let _ = fs::remove_file(root.join(WORKED));
    match fs::remove_file(root.join("bin").join(MANIFEST)) {
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => {
            Err(error).context("the native engine of the version before could not be set aside")
        }
        _ => Ok(()),
    }
}

/// The converted game to start for `title`: `None` where there is none or it is not wanted, an error where it cannot be
/// trusted (the caller falls back to the hosted engine and says why).
pub fn find(root: &Path, title: &Path, doc: &LmbDoc) -> Result<Option<Beside>> {
    let bin = root.join("bin");
    if !wanted(doc) || !bin.join(MANIFEST).is_file() {
        return Ok(None);
    }
    let manifest: serde_json::Value = serde_json::from_slice(&fs::read(bin.join(MANIFEST))?).context(MANIFEST)?;
    let recorded = |section: &str, name: &str| {
        manifest[section][name].as_str().map(str::to_owned).with_context(|| format!("{MANIFEST}: no {name}"))
    };
    let mut files = vec![(title.to_owned(), recorded("input_sha256", "title_exe")?)];
    for (file, name) in PARTS {
        files.push((bin.join(file), recorded("output_sha256", name)?));
    }
    // 300 MB in all: read at the same time.
    let read = std::thread::scope(|scope| {
        let jobs: Vec<_> = files.iter().map(|(path, _)| scope.spawn(move || discover::open_read_guard(path))).collect();
        jobs.into_iter()
            .map(|job| job.join().unwrap_or_else(|_| Err(anyhow::anyhow!("a file could not be read"))))
            .collect::<Result<Vec<_>>>()
    })?;
    ensure!(read[0].1.eq_ignore_ascii_case(&files[0].1), "it was made from another version of the game");
    for ((path, wanted), (_, hash)) in files.iter().zip(&read).skip(1) {
        ensure!(hash.eq_ignore_ascii_case(wanted), "{} is not the file it was made with", path.display());
    }
    let (image, hash) = read.into_iter().nth(1).context(EXE)?;
    Ok(Some(Beside { exe: bin.join(EXE), image, hash }))
}

impl Beside {
    /// Makes `release` start this image, with what `7th.exe` reads from its command line in `vars`.
    pub fn take_over(self, release: &mut discover::Release, root: &Path, title: &Path, vars: &mut Map<String>) -> Result<()> {
        let text = |path: PathBuf| -> Result<String> {
            ensure!(path.is_absolute(), "{} is not a full path", path.display());
            Ok(path.to_str().with_context(|| format!("{} is not valid Unicode", path.display()))?.to_owned())
        };
        let data = root.join(vars.get("LARP_DATA_DIR").map_or(Path::new("data"), Path::new));
        for (key, value) in [
            ("LARP_GAME_DIR", text(title.parent().context("game folder")?.to_owned())?),
            ("LARP_CONFIG", text(root.join("lmb.toml"))?),
            ("LARP_PROGRESS_FILE", text(root.join("logs").join("prewarm-progress.json"))?),
            ("LARP_DATA_DIR", text(data)?),
            ("LARP_CACHE_DIR", text(root.join(CACHE))?),
            ("LARP_SHADER_PACK_ONLY", "0".into()),
        ] {
            vars.insert(key.into(), value);
        }
        release.exe = self.exe;
        release.image = Some(self.image);
        release.hash = self.hash;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn install(root: &Path) -> Result<PathBuf> {
        fs::create_dir_all(root.join("bin"))?;
        let title = root.join("game").join("title.exe");
        fs::create_dir_all(title.parent().unwrap())?;
        fs::write(&title, b"title")?;
        let sha = |bytes: &[u8]| format!("{:x}", <sha2::Sha256 as sha2::Digest>::digest(bytes));
        let mut outputs = serde_json::Map::new();
        for (file, name) in PARTS {
            fs::write(root.join("bin").join(file), name)?;
            outputs.insert(name.into(), sha(name.as_bytes()).into());
        }
        let manifest = serde_json::json!({ "input_sha256": { "title_exe": sha(b"title") }, "output_sha256": outputs });
        fs::write(root.join("bin").join(MANIFEST), serde_json::to_vec(&manifest)?)?;
        Ok(title)
    }

    /// The converter, without the game: writes what a real one does.
    struct Fake {
        fails: bool,
        ran: std::cell::Cell<u32>,
    }

    impl ToolRunner for Fake {
        fn run(&self, c: &ToolCommand, _: &AtomicBool, on_line: &mut dyn FnMut(ToolStream, &str)) -> Result<native_setup::ToolExit> {
            self.ran.set(self.ran.get() + 1);
            on_line(ToolStream::Stdout, "[2/5] Staging and hashing HAL");
            if self.fails {
                on_line(ToolStream::Stderr, "title SHA-256 does not match");
                return Ok(native_setup::ToolExit { code: Some(1) });
            }
            let after = |flag: &str| PathBuf::from(&c.args[c.args.iter().position(|a| a == flag).unwrap() + 1]);
            let (out, tools, title) = (after("--out-dir"), after("--tools-dir"), after("--title-exe"));
            fs::create_dir_all(&out)?;
            fs::write(out.join("larp.exe"), b"converted")?;
            for dll in ["larp_hal.dll", "larp_runtime.dll"] {
                fs::copy(tools.join(dll), out.join(dll))?;
            }
            let of = |path: PathBuf| mods::sha256_file_hex(&path);
            let outputs = PARTS.iter().map(|(_, n)| Ok(((*n).into(), of(out.join(n))?.into()))).collect::<Result<serde_json::Map<_, _>>>()?;
            let manifest = serde_json::json!({ "input_sha256": { "title_exe": of(title)? }, "output_sha256": outputs });
            fs::write(out.join(MANIFEST), manifest.to_string())?;
            Ok(native_setup::ToolExit { code: Some(0) })
        }
    }

    #[test]
    fn the_first_start_makes_the_native_engine_and_an_update_makes_the_next_one() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let root = &resolved_root(dir.path())?;
        let title = root.join("game/title.exe");
        for (file, text) in [
            ("game/title.exe", "title"),
            ("bin/7th.exe", "hosted"),
            ("bin/native-tools/larp-convert.exe", "tool"),
            ("bin/native-tools/larp_hal.dll", "hal"),
            ("bin/native-tools/larp_runtime.dll", "runtime 1"),
        ] {
            fs::create_dir_all(root.join(file).parent().unwrap())?;
            fs::write(root.join(file), text)?;
        }
        let (on, fake) = (LmbDoc::default(), Fake { fails: false, ran: Default::default() });
        assert!(expected(root) && offered(root) && find(root, &title, &on)?.is_none());
        let mut steps = Vec::new();
        assert!(renew_with(root, &title, &fake, &mut |done, total| steps.push((done, total)))?);
        assert_eq!(steps, [(1, 5)]);
        assert!(find(root, &title, &on)?.is_some() && !root.join(STAGING).exists());
        assert!(!renew_with(root, &title, &fake, &mut |_, _| ())?, "made once");

        // Another library, as an update or the online files bring it; then another build of the game.
        fs::write(root.join(RUNTIME), "runtime 2")?;
        assert!(renew_with(root, &title, &fake, &mut |_, _| ())?);
        assert_eq!(fs::read(root.join("bin/larp_runtime.dll"))?, b"runtime 2");
        fs::write(&title, "title 2")?;
        let refuses = Fake { fails: true, ran: Default::default() };
        let why = format!("{:#}", renew_with(root, &title, &refuses, &mut |_, _| ()).unwrap_err());
        assert!(why.contains("does not match"), "{why}");
        assert!(find(root, &title, &on).is_err(), "7th.exe starts: the native one is of the other game");
        assert!(!renew_with(root, &title, &refuses, &mut |_, _| ())?);
        assert_eq!(refuses.ran.get(), 1, "not tried again at every start");
        retry(root);
        assert!(renew_with(root, &title, &fake, &mut |_, _| ())? && find(root, &title, &on)?.is_some());

        // It crashes before it ever ran well: 7th.exe is back. After one good game it is not judged again.
        assert!(ended(root, -1073741819)? && refused(root) && !expected(root));
        assert!(!renew_with(root, &title, &fake, &mut |_, _| ())? && find(root, &title, &on)?.is_none());
        retry(root);
        assert!(!refused(root) && renew_with(root, &title, &fake, &mut |_, _| ())?);
        assert!(!ended(root, 0)? && !ended(root, 1)? && find(root, &title, &on)?.is_some());
        Ok(())
    }

    #[test]
    fn a_whole_converted_game_is_started_and_anything_else_leaves_the_hosted_engine() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let root = dir.path();
        let title = install(root)?;
        let on = LmbDoc::default();
        assert!(expected(root), "no lmb.toml yet");
        fs::write(root.join("lmb.toml"), "[launcher]\nnative = \"off\"\n")?;
        assert!(!expected(root));
        fs::remove_file(root.join("lmb.toml"))?;
        let found = find(root, &title, &on)?.context("not found")?;
        assert_eq!(found.exe, root.join("bin").join(EXE));
        drop(found);

        fs::write(&title, b"title 1.0.3")?;
        assert!(find(root, &title, &on).is_err(), "made from another build of the game");
        fs::write(&title, b"title")?;
        fs::write(root.join("bin/larp_runtime.dll"), b"half a copy")?;
        assert!(find(root, &title, &on).is_err());
        fs::remove_file(root.join("bin/larp_runtime.dll"))?;
        assert!(find(root, &title, &on).is_err());
        retire(root)?;
        retire(root)?;
        assert!(!expected(root));
        assert!(find(root, &title, &on)?.is_none(), "no manifest: no converted game");
        Ok(())
    }
}
