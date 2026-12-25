//! What is said when deeds are done: a line for each, but never a flood. Whoever comes with an old
//! save reads one line for all of it.

use std::collections::BTreeSet;

use super::Done;

/// Lines said at most within [`SPELL`] seconds; what comes on top is one line at its end.
pub const LINES: usize = 2;
pub const SPELL: f64 = 10.0;

/// Lines about one friend within [`FRIEND_SPELL`] seconds, whatever their game sends.
pub const FRIEND_LINES: usize = 3;
pub const FRIEND_SPELL: f64 = 60.0;

/// "Not There (2 of 3): 80 coins".
pub fn line(d: &Done) -> String {
    let deed = d.deed();
    let n = deed.steps.len();
    let step = if n > 1 {
        format!(" ({} of {n})", d.step + 1)
    } else {
        String::new()
    };
    let gifts: Vec<String> = d.step().gifts.iter().map(|g| g.describe()).collect();
    format!("Deed: {}{step}. {}", deed.name, gifts.join(", "))
}

/// What a friend's big one reads like.
pub fn friend_line(who: &str, num: u16, step: u8) -> Option<String> {
    let d = super::by_num(num)?;
    let n = d.steps.len();
    let i = usize::from(step);
    if !d.steps.get(i)?.big {
        return None;
    }
    Some(if n > 1 && i + 1 < n {
        format!("{who}: {} ({} of {n})", d.name, i + 1)
    } else {
        format!("{who}: {}", d.name)
    })
}

/// The one line for everything the save showed already when the session began. It counts like the
/// page does: a deed is done with its last step.
pub fn already(done: &[Done]) -> Option<String> {
    let coins: u32 = done.iter().map(Done::coins).sum();
    let pay = if coins > 0 {
        format!(" (+{coins} coins)")
    } else {
        String::new()
    };
    let nums: BTreeSet<u16> = done.iter().map(|d| d.num).collect();
    let last = |d: &&Done| d.step + 1 == d.deed().steps.len();
    let whole = done.iter().filter(last).count();
    let part = nums.len() - whole;
    let what = match (whole, part) {
        (0, 0) => return None,
        (1, 0) => format!("Yours already: {}", done[0].deed().name),
        (0, 1) => format!("Yours already in part: {}", done[0].deed().name),
        (n, 0) => format!("{n} deeds were yours already"),
        (0, n) => format!("{n} deeds were yours in part already"),
        (1, n) => format!("1 deed was yours already, {n} more in part"),
        (n, m) => format!("{n} deeds were yours already, {m} more in part"),
    };
    Some(format!("{what}{pay}. See Deeds."))
}

/// Decides what is said and when.
#[derive(Debug, Default)]
pub struct Herald {
    /// When this spell began, and the lines said in it.
    since: Option<f64>,
    said: usize,
    /// Not said yet: deeds, and their coins.
    more: Vec<Done>,
}

impl Herald {
    /// Steps done in play at `now`: the lines to say at once.
    pub fn done(&mut self, now: f64, done: Vec<Done>) -> Vec<String> {
        let mut out = Vec::new();
        for d in done {
            if self.since.is_none() {
                self.since = Some(now);
                self.said = 0;
            }
            if self.said < LINES {
                self.said += 1;
                out.push(line(&d));
            } else {
                self.more.push(d);
            }
        }
        out
    }

    /// The line for what was held back, when the spell is over.
    pub fn tick(&mut self, now: f64) -> Option<String> {
        if self.since.is_none_or(|t| now - t < SPELL) {
            return None;
        }
        self.since = None;
        let more = std::mem::take(&mut self.more);
        match more.as_slice() {
            [] => None,
            [d] => Some(line(d)),
            _ => {
                let coins: u32 = more.iter().map(Done::coins).sum();
                let pay = if coins > 0 {
                    format!(" (+{coins} coins)")
                } else {
                    String::new()
                };
                Some(format!("{} more steps done{pay}. See Deeds.", more.len()))
            }
        }
    }
}

/// How often a friend was heard of lately.
#[derive(Debug, Default)]
pub struct Heard(Vec<f64>);

impl Heard {
    /// Whether another line of theirs may be shown at `now`.
    pub fn may(&mut self, now: f64) -> bool {
        self.0.retain(|t| now - *t < FRIEND_SPELL);
        if self.0.len() >= FRIEND_LINES {
            return false;
        }
        self.0.push(now);
        true
    }
}
