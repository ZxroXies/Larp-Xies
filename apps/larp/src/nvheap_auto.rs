//! After a crash: offer to raise NVIDIA's shader heap, with the user's consent.
//!
//! The driver's 512 MiB default is a known cause of `0x887A0005` Device Lost
//! (#2925, #3281). `larp nv-profile --mb 2048` fixes it, but it needs an
//! Administrator shell and most players never see the advisor's line: they
//! only see the game close. A driver update can also put the value back to
//! the default while the profile stays.
//!
//! So at the start of `larp run`, and only when every one of these holds:
//! - the last run ended in a device removal (`larp_gpu::removal_mark`),
//! - the heap this `larp.exe` gets is below 1024 MiB, read from its own
//!   profile (`nvprofile::startup_heap`),
//! - the write would touch only our own profile or none
//!   (`nvprofile::writes_only_ours`: create-only, as asked of #3131),
//! - the user has not said "no" before ([`DECLINED`]) and the advisor is on
//!   (environment or settings menu, read after `run::menu_choices`),
//!
//! a Windows dialog says what happened, what would change and how to undo
//! it, and asks. Only a "Yes" runs `larp nv-profile --mb <size>` as
//! Administrator (Windows' own prompt follows); it is waited for, the heap
//! is read back, and the result is shown. A "No" is remembered and never
//! asked again. The size is 1024 MiB on cards with up to 10 GB of video
//! memory and 2048 MiB above that (README, step 3).

/// The file beside `larp.exe` that remembers a "no".
pub const DECLINED: &str = "nv-heap-declined.mark";

/// What the start found, for [`should_offer`].
#[derive(Clone, Copy, Debug)]
pub struct Found {
    /// The last run ended in a device removal.
    pub removed_last_run: bool,
    /// `nvprofile::startup_heap`: the size (none: the driver's default) and
    /// whether it was read from this program's own profile.
    pub heap: Option<(Option<u32>, bool)>,
    /// `nvprofile::writes_only_ours`.
    pub writes_only_ours: bool,
    /// [`DECLINED`] is there.
    pub declined: bool,
    /// `LARP_NO_ADVISOR=1`, from the environment or the settings menu.
    pub advisor_off: bool,
}

/// Whether to ask (the module's comment).
pub fn should_offer(found: Found) -> bool {
    let small = matches!(found.heap, Some((mb, true)) if mb.is_none_or(|mb| mb < 1024));
    found.removed_last_run && small && found.writes_only_ours && !found.declined && !found.advisor_off
}

/// The size offered for a card with `vram_mb` of video memory: 1024 MiB up
/// to 10 GB (and when it is not known), 2048 MiB above.
pub fn size_for(vram_mb: Option<u64>) -> u32 {
    match vram_mb {
        Some(mb) if mb > 10 * 1024 + 512 => 2048,
        _ => 1024,
    }
}

/// The dialog's text.
pub fn question(mb: u32, now: Option<u32>) -> String {
    let now = now.map_or_else(|| "512 MiB (the driver's default)".to_owned(), |mb| format!("{mb} MiB"));
    format!(
        "The last run of larp ended with the GPU device removed (0x887A0005).\n\n\
         A common cause on NVIDIA is the driver's shader heap: larp.exe gets {now}.\n\n\
         Raise it to {mb} MiB? This adds larp.exe to the NVIDIA driver profile \
         \"Larp (shader heap)\". It changes nothing else, and Windows will ask \
         for Administrator once.\n\n\
         Undo at any time: larp.exe nv-profile --remove\n\n\
         \"No\" is remembered and you will not be asked again."
    )
}

/// How the asked write ended, from what [`elevate`] returned and the heap
/// read back afterwards (`None`: the read-back itself was not available).
///
/// [`elevate`]: larp_hle::settings::elevate
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// Read back at or above the size asked.
    Set,
    /// The Administrator prompt was refused: nothing ran.
    Refused,
    /// `nv-profile` ran and failed (non-zero exit), and the read-back does
    /// not show the size.
    Failed(u32),
    /// `nv-profile` ran and the read-back shows a smaller heap.
    NotSet,
    /// The read-back was not available (driver or lookup), the profile has
    /// no heap value to read, or the child's exit code was not; the change
    /// cannot be confirmed either way.
    Unverified,
}

pub fn outcome(ended: larp_hle::settings::Elevated, read: Option<Option<u32>>, mb: u32) -> Outcome {
    use larp_hle::settings::Elevated;
    match (ended, read) {
        (_, Some(Some(read))) if read >= mb => Outcome::Set,
        (Elevated::Refused, _) => Outcome::Refused,
        (Elevated::Ended(code), _) if code != 0 => Outcome::Failed(code),
        (Elevated::Ended(_), Some(Some(_))) => Outcome::NotSet,
        (Elevated::Ended(_) | Elevated::Started, _) => Outcome::Unverified,
    }
}

/// The result dialog's text.
pub fn result_text(mb: u32, outcome: Outcome) -> String {
    match outcome {
        Outcome::Set => format!(
            "The shader heap for larp.exe is now {mb} MiB.\n\n\
             It is certain from the next start on.\n\
             Undo at any time: larp.exe nv-profile --remove"
        ),
        Outcome::Refused => format!(
            "Nothing was changed: the Administrator prompt was refused.\n\n\
             To do it later, from an Administrator terminal: larp.exe nv-profile --mb {mb}"
        ),
        Outcome::Failed(code) => format!(
            "larp nv-profile failed (exit code {code}); the shader heap was not raised.\n\n\
             The log (logs\\play.log) has the details; by hand: larp.exe nv-profile --mb {mb}"
        ),
        Outcome::NotSet => format!(
            "larp nv-profile ran, but the driver still gives larp.exe less than {mb} MiB.\n\n\
             By hand, from an Administrator terminal: larp.exe nv-profile --mb {mb}"
        ),
        Outcome::Unverified => "larp nv-profile ran, but the result could not be read back from the driver.\n\n\
             Check it with: larp.exe nv-profile\n\
             Undo at any time: larp.exe nv-profile --remove"
            .to_owned(),
    }
}

#[cfg(windows)]
mod dialog {
    #[link(name = "user32")]
    unsafe extern "system" {
        fn MessageBoxW(hwnd: *mut std::ffi::c_void, text: *const u16, caption: *const u16, kind: u32) -> i32;
    }

    const MB_YESNO: u32 = 0x4;
    const MB_OK: u32 = 0x0;
    const MB_ICONWARNING: u32 = 0x30;
    const MB_ICONINFORMATION: u32 = 0x40;
    const MB_TOPMOST: u32 = 0x40000;
    const IDYES: i32 = 6;

    fn show(text: &str, kind: u32) -> i32 {
        let wide = |t: &str| t.encode_utf16().chain([0]).collect::<Vec<u16>>();
        let (text, caption) = (wide(text), wide("larp: NVIDIA shader heap"));
        // SAFETY: zero-ended strings that live through the call; no owner.
        unsafe { MessageBoxW(std::ptr::null_mut(), text.as_ptr(), caption.as_ptr(), kind | MB_TOPMOST) }
    }

    /// Asks; true for "Yes".
    pub fn ask(text: &str) -> bool {
        show(text, MB_YESNO | MB_ICONWARNING) == IDYES
    }

    pub fn tell(text: &str) {
        show(text, MB_OK | MB_ICONINFORMATION);
    }
}

/// The offer at the start of `larp run` (the module's comment), after the
/// settings menu's choices are in the environment. Returns the heap read
/// back after a write, to replace `heap` for the rest of the start.
#[cfg(windows)]
pub fn offer(heap: Option<(Option<u32>, bool)>, own: Option<String>) -> Option<(Option<u32>, bool)> {
    let removed_last_run = larp_gpu::removal_mark::take();
    if !removed_last_run {
        return None;
    }
    let declined_at = std::env::current_exe().ok()?.parent()?.join(DECLINED);
    let found = Found {
        removed_last_run,
        heap,
        writes_only_ours: crate::nvprofile::writes_only_ours(),
        declined: declined_at.exists(),
        advisor_off: std::env::var("LARP_NO_ADVISOR").is_ok_and(|v| v.trim() == "1"),
    };
    if !should_offer(found) {
        if found.declined {
            println!("nvidia         shader heap offer: declined before ({DECLINED}); `larp nv-profile --mb 1024` (or 2048) sets it by hand");
        }
        return None;
    }
    let mb = size_for(larp_gpu::nvidia_vram_mb());
    let now = heap.and_then(|(mb, _)| mb);
    println!("nvidia         device removal last run, shader heap below 1024 MiB: asking the user to raise it to {mb} MiB");
    if !dialog::ask(&question(mb, now)) {
        if let Err(error) = std::fs::write(&declined_at, b"the shader heap offer was declined\n") {
            println!("nvidia         shader heap offer declined; could not remember it ({error})");
        } else {
            println!("nvidia         shader heap offer declined; not asked again (delete {DECLINED} to be asked)");
        }
        return None;
    }
    let ended = larp_hle::settings::elevate(&format!("nv-profile --mb {mb}"), true);
    let after = own.and_then(|own| crate::nvprofile::startup_heap(Ok(own)));
    let text = result_text(mb, outcome(ended, after.map(|(read, _)| read), mb));
    println!("nvidia         shader heap offer: {}", text.lines().next().unwrap_or_default());
    dialog::tell(&text);
    after
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found() -> Found {
        Found {
            removed_last_run: true,
            heap: Some((None, true)),
            writes_only_ours: true,
            declined: false,
            advisor_off: false,
        }
    }

    #[test]
    fn asked_after_a_removal_with_the_default_heap() {
        assert!(should_offer(found()));
        assert!(should_offer(Found { heap: Some((Some(512), true)), ..found() }));
    }

    #[test]
    fn never_asked_by_default_without_a_removal() {
        assert!(!should_offer(Found { removed_last_run: false, ..found() }));
    }

    #[test]
    fn not_asked_when_the_heap_is_already_raised_or_unknown() {
        assert!(!should_offer(Found { heap: Some((Some(1024), true)), ..found() }));
        assert!(!should_offer(Found { heap: Some((Some(2048), true)), ..found() }));
        assert!(!should_offer(Found { heap: None, ..found() }));
        // Read through another profile: not ours to judge.
        assert!(!should_offer(Found { heap: Some((None, false)), ..found() }));
    }

    #[test]
    fn create_only_a_no_and_the_advisor_switch_are_respected() {
        assert!(!should_offer(Found { writes_only_ours: false, ..found() }));
        assert!(!should_offer(Found { declined: true, ..found() }));
        assert!(!should_offer(Found { advisor_off: true, ..found() }));
    }

    #[test]
    fn the_size_follows_the_readme() {
        assert_eq!(size_for(None), 1024);
        assert_eq!(size_for(Some(8 * 1024)), 1024);
        assert_eq!(size_for(Some(10 * 1024)), 1024);
        assert_eq!(size_for(Some(12 * 1024)), 2048);
        assert_eq!(size_for(Some(24 * 1024)), 2048);
    }

    #[test]
    fn the_question_says_what_changes_and_how_to_undo_it() {
        let q = question(2048, None);
        assert!(q.contains("512 MiB (the driver's default)"));
        assert!(q.contains("2048 MiB"));
        assert!(q.contains("Larp (shader heap)"));
        assert!(q.contains("nv-profile --remove"));
        assert!(q.contains("not be asked again"));
    }

    #[test]
    fn outcome_tells_a_failure_from_an_unverified_read_back() {
        use larp_hle::settings::Elevated::*;
        // #4980 review: a missing read-back after a successful run is not "nothing changed".
        assert_eq!(outcome(Ended(0), None, 2048), Outcome::Unverified);
        assert_eq!(outcome(Started, None, 2048), Outcome::Unverified);
        assert_eq!(outcome(Ended(0), Some(Some(2048)), 2048), Outcome::Set);
        // #4980 review nit: a profile with no heap value read is unknown, not smaller.
        assert_eq!(outcome(Ended(0), Some(None), 2048), Outcome::Unverified);
        assert_eq!(outcome(Ended(0), Some(Some(512)), 2048), Outcome::NotSet);
        assert_eq!(outcome(Ended(1), None, 2048), Outcome::Failed(1));
        assert_eq!(outcome(Ended(1), Some(None), 2048), Outcome::Failed(1));
        assert_eq!(outcome(Refused, None, 2048), Outcome::Refused);
        assert_eq!(outcome(Refused, Some(Some(2048)), 2048), Outcome::Set);
    }

    #[test]
    fn only_a_confirmed_failure_says_nothing_changed() {
        assert!(result_text(2048, Outcome::Refused).starts_with("Nothing was changed"));
        assert!(!result_text(2048, Outcome::Unverified).contains("Nothing was changed"));
        assert!(result_text(2048, Outcome::Unverified).contains("could not be read back"));
        assert!(result_text(1024, Outcome::Refused).contains("--mb 1024"));
    }
}
