//! The user's plot style folder: plot style tables kept as files on the computer, which every
//! drawing can use (STYLESMANAGER `where: "folder"`, `docs/plot-styles.md`).
//!
//! Each table is one file in our own format ([`cadcraft_doc::PlotStyleTable::to_file_text`]),
//! named after the table plus `.json`: `studio.ctb.json` holds `studio.ctb`. Native builds use
//! the `plotstyles` folder of the CADCraft settings directory ([`crate::settings_dir::current`]);
//! the web keeps the tables for the session. A host can install another store with
//! [`set_plot_style_store`] (first call wins).
//!
//! The tables read are handed to `cadcraft_doc` ([`cadcraft_doc::set_plot_style_folder`]), so
//! layouts, plots and the screen find them by name like the drawing's own tables.

use std::sync::{Mutex, OnceLock};

use cadcraft_doc::PlotStyleTable;

/// Ending of a table file.
pub const FILE_EXT: &str = ".json";
/// Most table files read from the folder.
pub const MAX_FILES: usize = 1000;

/// Where table files live. Names are file names ending in [`FILE_EXT`]; the engine never passes paths.
#[derive(Clone, Copy)]
pub struct PlotStyleStore {
    /// The folder as the user would look for it, if it is a place on disk.
    pub location: fn() -> Option<String>,
    /// File names in the folder.
    pub list: fn() -> std::result::Result<Vec<String>, String>,
    pub read: fn(&str) -> std::result::Result<String, String>,
    pub write: fn(&str, &str) -> std::result::Result<(), String>,
    pub delete: fn(&str) -> std::result::Result<(), String>,
}

static STORE: OnceLock<PlotStyleStore> = OnceLock::new();
static MEMORY: Mutex<Vec<(String, String)>> = Mutex::new(Vec::new());
/// Files skipped by the last read, with the reason.
static WARNINGS: Mutex<Vec<String>> = Mutex::new(Vec::new());
/// Which file holds each table the last read found: (table name, file name). A file need not be
/// named after its table (`studio.json` holds `studio.ctb`), and edits go back to that file.
static SOURCES: Mutex<Vec<(String, String)>> = Mutex::new(Vec::new());
static READ_ONCE: OnceLock<()> = OnceLock::new();
/// Held through a whole read, so a read that started before a change can't hand `cadcraft_doc`
/// its older list after the read that follows the change.
static READING: Mutex<()> = Mutex::new(());

/// Install the host's plot style folder (first call wins).
pub fn set_plot_style_store(s: PlotStyleStore) {
    let _ = STORE.set(s);
}

/// Whether `name` can be a table file's name: no path separators, no leading dot, no characters
/// a file system refuses, at most 200 characters (the file name adds its ending).
pub fn valid_table_name(name: &str) -> bool {
    let n = name.trim();
    !n.is_empty()
        && n == name
        && n.chars().count() <= 200
        && !n.starts_with('.')
        && !n.ends_with('.')
        && !n.chars().any(|c| c.is_control() || matches!(c, '/' | '\\' | ':' | '<' | '>' | '"' | '|' | '?' | '*'))
}

/// The file that holds table `name`.
pub fn file_name(name: &str) -> String {
    format!("{name}{FILE_EXT}")
}

impl PlotStyleStore {
    /// A folder kept in memory for the life of the process.
    pub fn memory() -> PlotStyleStore {
        fn lock() -> std::result::Result<std::sync::MutexGuard<'static, Vec<(String, String)>>, String> {
            MEMORY.lock().map_err(|_| "the plot style folder is unavailable".to_string())
        }
        PlotStyleStore {
            location: || None,
            list: || Ok(lock()?.iter().map(|(n, _)| n.clone()).collect()),
            read: |n| lock()?.iter().find(|(f, _)| f == n).map(|(_, t)| t.clone()).ok_or_else(|| format!("{n}: no such file")),
            write: |n, t| {
                let mut m = lock()?;
                m.retain(|(f, _)| f != n);
                m.push((n.to_string(), t.to_string()));
                Ok(())
            },
            delete: |n| {
                let mut m = lock()?;
                let before = m.len();
                m.retain(|(f, _)| f != n);
                if m.len() == before { Err(format!("{n}: no such file")) } else { Ok(()) }
            },
        }
    }

    /// The `plotstyles` folder of the CADCraft settings directory.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn settings_folder() -> PlotStyleStore {
        fn dir() -> std::result::Result<std::path::PathBuf, String> {
            crate::settings_dir::current()
                .map(|r| r.join("plotstyles"))
                .ok_or_else(|| "there is no settings folder for plot style tables".to_string())
        }
        fn file(n: &str) -> std::result::Result<std::path::PathBuf, String> {
            let ok = n.strip_suffix(FILE_EXT).is_some_and(valid_table_name);
            if !ok {
                return Err(format!("`{n}` is not a plot style table file name"));
            }
            Ok(dir()?.join(n))
        }
        PlotStyleStore {
            location: || dir().ok().map(|d| d.display().to_string()),
            list: || {
                let d = dir()?;
                crate::file_access::check_read(&d)?;
                let rd = match std::fs::read_dir(d) {
                    Ok(rd) => rd,
                    Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
                    Err(e) => return Err(e.to_string()),
                };
                // All of them: `reload` keeps the first [`MAX_FILES`] in name order and says so.
                Ok(rd.filter_map(|e| e.ok()?.file_name().into_string().ok()).filter(|n| n.ends_with(FILE_EXT) && !n.starts_with('.')).collect())
            },
            read: |n| {
                let p = file(n)?;
                crate::file_access::check_read(&p)?;
                let bytes = crate::capped_read::read_capped(&p, cadcraft_doc::MAX_TABLE_FILE).map_err(|e| format!("{n}: {e}"))?;
                String::from_utf8(bytes).map_err(|e| format!("{n}: {e}"))
            },
            write: |n, t| {
                let p = file(n)?;
                crate::file_access::check_write(&p)?;
                std::fs::create_dir_all(dir()?).map_err(|e| e.to_string())?;
                crate::atomic_write::write_atomic(&p, t.as_bytes()).map_err(|e| format!("{n}: {e}"))
            },
            delete: |n| {
                let p = file(n)?;
                crate::file_access::check_write(&p)?;
                std::fs::remove_file(p).map_err(|e| format!("{n}: {e}"))
            },
        }
    }
}

fn store() -> PlotStyleStore {
    *STORE.get_or_init(|| {
        #[cfg(not(target_arch = "wasm32"))]
        {
            PlotStyleStore::settings_folder()
        }
        #[cfg(target_arch = "wasm32")]
        {
            PlotStyleStore::memory()
        }
    })
}

/// The folder as the user would look for it (`None` on the web or without a settings folder).
pub fn location() -> Option<String> {
    (store().location)()
}

/// Files the last read skipped, and why.
pub fn warnings() -> Vec<String> {
    WARNINGS.lock().map(|w| w.clone()).unwrap_or_default()
}

/// The table a file holds: named after the file (so renaming the file renames the table), with
/// the `.ctb`/`.stb` ending its kind asks for.
fn table_from_file(file: &str, text: &str) -> std::result::Result<PlotStyleTable, String> {
    let mut t = PlotStyleTable::from_file_text(text)?;
    let stem = file.strip_suffix(FILE_EXT).unwrap_or(file);
    let ext = if t.is_color_dependent() { ".ctb" } else { ".stb" };
    let lower = stem.to_ascii_lowercase();
    t.name = if lower.ends_with(ext) {
        stem.to_string()
    } else if lower.ends_with(".ctb") || lower.ends_with(".stb") {
        return Err(format!("the file name ends in {} but the table is {}", &stem[stem.len() - 4..], kind_words(&t)));
    } else {
        format!("{stem}{ext}")
    };
    Ok(t)
}

fn kind_words(t: &PlotStyleTable) -> &'static str {
    if t.is_color_dependent() { "colour-dependent (.ctb)" } else { "named (.stb)" }
}

/// Read the folder again and hand its tables to `cadcraft_doc`. Unreadable files are skipped and
/// listed in [`warnings`]; a folder that can't be listed counts as empty.
pub fn reload() -> Vec<PlotStyleTable> {
    let _reading = READING.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let st = store();
    let mut warn = Vec::new();
    let mut tables: Vec<PlotStyleTable> = Vec::new();
    let mut sources = Vec::new();
    match (st.list)() {
        Ok(mut files) => {
            files.sort();
            if files.len() > MAX_FILES {
                warn.push(format!("only the first {MAX_FILES} files by name are read; {} more were left out", files.len() - MAX_FILES));
            }
            for f in files.iter().take(MAX_FILES) {
                match (st.read)(f).and_then(|text| table_from_file(f, &text)) {
                    Ok(t) if tables.iter().any(|x| x.name.eq_ignore_ascii_case(&t.name)) => {
                        warn.push(format!("{f}: another file already holds `{}`", t.name));
                    }
                    Ok(t) => {
                        sources.push((t.name.clone(), f.clone()));
                        tables.push(t);
                    }
                    Err(e) => warn.push(format!("{f}: {e}")),
                }
            }
        }
        Err(e) => warn.push(e),
    }
    // AutoCAD's own `.ctb` files (its Plot Styles folders, and any in ours), after our tables:
    // a table of ours of the same name wins, so an edited copy replaces the original. Only
    // with a folder on disk: a store kept in memory (the web, tests) holds just its own tables.
    let on_disk = (st.location)().is_some();
    for t in if on_disk { ctb_files(&mut warn) } else { Vec::new() } {
        if !tables.iter().any(|x| x.name.eq_ignore_ascii_case(&t.name)) {
            tables.push(t);
        }
    }
    tables.sort_by_key(|t| t.name.to_lowercase());
    if let Ok(mut w) = WARNINGS.lock() {
        *w = warn;
    }
    if let Ok(mut x) = SOURCES.lock() {
        *x = sources;
    }
    cadcraft_doc::set_plot_style_folder(tables.clone());
    let _ = READ_ONCE.set(());
    tables
}

/// The `.ctb` files of the folders AutoCAD keeps its plot style tables in, read as tables named
/// after the file (`AF.CTB`): `CADCRAFT_PLOT_STYLES` (folders separated as in PATH), our own
/// folder, and every `Plot Styles` folder under `%APPDATA%\Autodesk`.
#[cfg(not(target_arch = "wasm32"))]
fn ctb_files(warn: &mut Vec<String>) -> Vec<PlotStyleTable> {
    let mut dirs: Vec<std::path::PathBuf> = std::env::var_os("CADCRAFT_PLOT_STYLES").map(|v| std::env::split_paths(&v).collect()).unwrap_or_default();
    if let Some(d) = crate::settings_dir::current() {
        dirs.push(d.join("plotstyles"));
    }
    if let Some(app) = std::env::var_os("APPDATA") {
        plot_style_dirs(&std::path::Path::new(&app).join("Autodesk"), 0, &mut dirs);
    }
    ctb_files_in(&dirs, warn)
}

/// The `.ctb` files in `dirs` (the first file of a name wins).
#[cfg(not(target_arch = "wasm32"))]
fn ctb_files_in(dirs: &[std::path::PathBuf], warn: &mut Vec<String>) -> Vec<PlotStyleTable> {
    let mut out: Vec<PlotStyleTable> = Vec::new();
    for dir in dirs {
        let Ok(rd) = std::fs::read_dir(dir) else { continue };
        let mut files: Vec<std::path::PathBuf> =
            rd.filter_map(|e| Some(e.ok()?.path())).filter(|p| p.extension().is_some_and(|x| x.eq_ignore_ascii_case("ctb"))).collect();
        files.sort();
        for f in files.into_iter().take(MAX_FILES) {
            let Some(name) = f.file_name().and_then(|n| n.to_str()).map(str::to_string) else { continue };
            if out.iter().any(|t| t.name.eq_ignore_ascii_case(&name)) || crate::file_access::check_read(&f).is_err() {
                continue;
            }
            match crate::capped_read::read_capped(&f, cadcraft_doc::MAX_TABLE_FILE)
                .map_err(|e| e.to_string())
                .and_then(|b| cadcraft_doc::table_from_ctb(&name, &b))
            {
                Ok(t) => out.push(t),
                Err(e) => warn.push(format!("{}: {e}", f.display())),
            }
        }
    }
    out
}

#[cfg(target_arch = "wasm32")]
fn ctb_files(_warn: &mut Vec<String>) -> Vec<PlotStyleTable> {
    Vec::new()
}

/// Folders named `Plot Styles` under `dir`, at most five levels down
/// (`Autodesk\AutoCAD LT 2027\R32\kor\Plot Styles`).
#[cfg(not(target_arch = "wasm32"))]
fn plot_style_dirs(dir: &std::path::Path, depth: usize, out: &mut Vec<std::path::PathBuf>) {
    if depth > 5 || out.len() > 50 {
        return;
    }
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let p = e.path();
        if !e.file_type().is_ok_and(|t| t.is_dir()) {
            continue;
        }
        if e.file_name().to_str().is_some_and(|n| n.eq_ignore_ascii_case("Plot Styles")) {
            out.push(p);
        } else {
            plot_style_dirs(&p, depth + 1, out);
        }
    }
}

/// Read the folder the first time a session starts; later calls do nothing.
pub fn read_once() {
    if READ_ONCE.get().is_none() {
        reload();
    }
}

/// The file that holds table `name`: the one the last read found it in, else one named after it
/// in any case.
fn held_by(st: &PlotStyleStore, name: &str) -> Option<String> {
    let known = SOURCES.lock().ok().and_then(|x| x.iter().find(|(t, _)| t.eq_ignore_ascii_case(name)).map(|(_, f)| f.clone()));
    known.or_else(|| {
        let file = file_name(name);
        (st.list)().unwrap_or_default().into_iter().find(|f| f.eq_ignore_ascii_case(&file))
    })
}

/// Write `t` to the folder and read it again. The file that held a table of the same name (under
/// another file name, or another case of it) is replaced, not doubled.
pub fn write(t: &PlotStyleTable) -> std::result::Result<(), String> {
    if !valid_table_name(&t.name) {
        return Err(format!("`{}` can't be a file name in the plot style folder (no / \\ : < > \" | ? * or leading dot)", t.name));
    }
    let st = store();
    let file = file_name(&t.name);
    let text = t.to_readable_file_text()?;
    let old = held_by(&st, &t.name).filter(|f| *f != file);
    (st.write)(&file, &text)?;
    let result = match old {
        None => Ok(()),
        Some(old) => {
            let files = (st.list)().unwrap_or_default();
            if files.contains(&old) && files.contains(&file) {
                // Two files: the old one would still win the next read.
                (st.delete)(&old).map_err(|e| format!("{file} was written, but {old} still holds the old `{}`: {e}", t.name))
            } else {
                // One file under two spellings (a disk that ignores case): the write went to the
                // old file. Remove it and write again, so the file takes the new spelling; if
                // that fails, put the table back under the old one.
                (st.delete)(&old).and_then(|()| match (st.write)(&file, &text) {
                    Ok(()) => Ok(()),
                    Err(e) => {
                        let _ = (st.write)(&old, &text);
                        Err(e)
                    }
                })
            }
        }
    };
    reload();
    result
}

/// Remove table `name` from the folder and read it again.
pub fn delete(name: &str) -> std::result::Result<(), String> {
    let st = store();
    let found = held_by(&st, name.trim()).ok_or_else(|| format!("the plot style folder has no table `{name}`"))?;
    let result = (st.delete)(&found);
    reload();
    result
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::*;

    /// A `.ctb` file holding `text` as a stored (uncompressed) zlib stream.
    fn ctb_file(text: &str) -> Vec<u8> {
        let data = text.as_bytes();
        let mut out = b"PIAFILEVERSION_2.0,CTBVER1,compress\r\npmzlibcodec".to_vec();
        out.extend_from_slice(&[0; 12]);
        out.extend_from_slice(&[0x78, 0x01, 0x01]);
        let len = data.len() as u16;
        out.extend_from_slice(&len.to_le_bytes());
        out.extend_from_slice(&(!len).to_le_bytes());
        out.extend_from_slice(data);
        let (mut a, mut b) = (1u32, 0u32);
        for &x in data {
            a = (a + u32::from(x)) % 65521;
            b = (b + a) % 65521;
        }
        out.extend_from_slice(&((b << 16) | a).to_be_bytes());
        out
    }

    #[test]
    fn autocad_ctb_files_become_tables() {
        let dir = std::env::temp_dir().join(format!("cadcraft-ctb-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let text = "description=\"pens\nplot_style{\n 6{\n  name=\"Color_7\n  color=-1023410176\n  lineweight=9\n }\n}\n";
        std::fs::write(dir.join("AF.CTB"), ctb_file(text)).unwrap();
        std::fs::write(dir.join("broken.ctb"), b"PIAFILEVERSION nothing").unwrap();
        std::fs::write(dir.join("notes.txt"), b"not a table").unwrap();
        let mut warn = Vec::new();
        let tables = ctb_files_in(std::slice::from_ref(&dir), &mut warn);
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(tables.len(), 1, "{warn:?}");
        let t = &tables[0];
        assert_eq!(t.name, "AF.CTB");
        assert_eq!(t.by_color(7).and_then(|s| s.lineweight), Some(30), "index 9 of the standard lineweights is 0.30 mm");
        assert!(warn.iter().any(|w| w.contains("broken.ctb")), "the unreadable file is reported: {warn:?}");
    }
}
