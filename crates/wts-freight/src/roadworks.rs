//! Road-works companies at the start of a new career (`job-offers-answers.md` 12.13.1).
//!
//! A timed company is one whose prefab definition has a `disabled_depot` link. On a new career the
//! economy is built at game minute 600; a xorshift128 generator seeded from that minute gives each
//! timed company, in ascending map-item uid order, its starting state from output 2n: state 1
//! (running) when floor((ON + OFF) * o / 2^32) < ON, else 2 (disabled). The first flips (pass 2) use
//! output n of a second fresh pass.

use crate::market::CompanyIn;

/// `running_timer` of the stock road-works prefabs: minutes running, minutes off.
pub const ON: u32 = 10_000;
pub const OFF: u32 = 30_000;
/// The game minute a new career's economy is built at.
pub const START_MINUTE: u32 = 600;

/// xorshift128 (Marsaglia, 32-bit) seeded from the economy's game minute.
pub struct Xor128 {
    x: u32,
    y: u32,
    z: u32,
    w: u32,
}

impl Xor128 {
    pub fn new(minute: u32) -> Xor128 {
        let s = if minute == 0 { 0x2E35_D5FF } else { minute };
        Xor128 { x: s, y: s.wrapping_add(s / 8), z: s.wrapping_add(s / 32), w: s.wrapping_mul(129) }
    }

    pub fn next(&mut self) -> u32 {
        let t = self.x ^ (self.x << 11);
        self.x = self.y;
        self.y = self.z;
        self.z = self.w;
        self.w = self.w ^ (self.w >> 19) ^ t ^ (t >> 8);
        self.w
    }
}

/// The starting state, 1 or 2, from one output.
pub fn state_of(o: u32) -> u8 {
    let k = (u64::from(ON + OFF) * u64::from(o)) >> 32;
    if k < u64::from(ON) { 1 } else { 2 }
}

/// The first flip, absolute game minute, from one pass-2 output and the state it starts in.
pub fn first_flip(minute: u32, state: u8, o: u32) -> u32 {
    let t = if state == 1 { ON } else { OFF };
    minute + ((2 * u64::from(t) * u64::from(o)) >> 32) as u32
}

/// `(state, first flip minute)` of each timed company, in the order given (ascending uid).
pub fn start(count: usize, minute: u32) -> Vec<(u8, u32)> {
    let mut p1 = Xor128::new(minute);
    let states: Vec<u8> = (0..count)
        .map(|_| {
            let s = state_of(p1.next());
            p1.next();
            s
        })
        .collect();
    let mut p2 = Xor128::new(minute);
    states.into_iter().map(|s| (s, first_flip(minute, s, p2.next()))).collect()
}

/// Sets `state` (1 or 2) and `first_flip` on every timed company of a new career.
pub fn assign(companies: &mut [CompanyIn], minute: u32) {
    let mut timed: Vec<usize> = (0..companies.len()).filter(|&i| companies[i].timed).collect();
    timed.sort_by_key(|&i| companies[i].uid);
    for (i, (s, f)) in timed.into_iter().zip(start(companies.iter().filter(|c| c.timed).count(), minute)) {
        companies[i].state = s;
        companies[i].first_flip = f;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Rows of the table in job-offers-answers.md 12.13.1: (n, state at 600, first flip minute).
    const TABLE: [(usize, u8, u32); 19] = [
        (0, 1, 606), (1, 1, 602), (2, 2, 619), (3, 1, 1337), (4, 2, 35775), (5, 1, 13231), (6, 2, 3549),
        (7, 1, 10357), (8, 2, 16523), (9, 2, 37756), (10, 2, 15461), (11, 2, 25482), (12, 2, 41374),
        (13, 2, 29584), (14, 1, 1027), (15, 2, 14158), (16, 2, 20078), (17, 2, 27034), (18, 2, 44250),
    ];

    #[test]
    fn spec_table_states_and_first_flips() {
        let got = start(19, START_MINUTE);
        for (n, s, f) in TABLE {
            assert_eq!(got[n], (s, f), "row {n}");
        }
        assert_eq!(got.iter().filter(|g| g.0 == 2).count(), 13);
    }

    #[test]
    fn assign_follows_uid_order() {
        let mk = |uid, timed| CompanyIn { uid, timed, ..CompanyIn::default() };
        let mut v = vec![mk(50, true), mk(10, false), mk(20, true), mk(30, true)];
        assign(&mut v, START_MINUTE);
        let t = start(3, START_MINUTE);
        assert_eq!((v[2].state, v[2].first_flip), t[0]);
        assert_eq!((v[3].state, v[3].first_flip), t[1]);
        assert_eq!((v[0].state, v[0].first_flip), t[2]);
        assert_eq!(v[1].state, 0);
    }
}

#[cfg(test)]
mod real_map {
    use super::*;

    /// On the real map 19 companies are timed and 13 of them start in state 2 (12.13.1).
    /// Needs the install; the site list goes to a scratch cache, never the shared one.
    #[test]
    #[ignore]
    fn state_two_count_on_the_usa_map() {
        let game = std::env::var("WTS_GAME").unwrap_or_else(|_| "F:/Steam/steamapps/common/American Truck Simulator".into());
        let vfs = wts_formats::vfs::Vfs::open(std::path::Path::new(&game)).unwrap();
        let jobs = wts_jobs::Jobs::new(4);
        let dir = std::env::temp_dir().join("wts-roadworks-test");
        std::fs::create_dir_all(&dir).unwrap();
        let sites = crate::sites::read(&vfs, &jobs, "usa", &dir.join("nav")).unwrap();
        let mut cs: Vec<CompanyIn> = sites.iter().map(|s| CompanyIn { uid: s.uid, timed: s.timed, token: s.company.clone(), ..CompanyIn::default() }).collect();
        assign(&mut cs, START_MINUTE);
        let timed = cs.iter().filter(|c| c.timed).count();
        let off = cs.iter().filter(|c| c.state == 2).count();
        eprintln!("timed {timed}, state 2: {off}");
        assert_eq!((timed, off), (19, 13));
    }
}
