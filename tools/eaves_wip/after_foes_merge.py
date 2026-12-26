def sub(p,pairs):
    s=open(p).read()
    for a,b in pairs:
        assert s.count(a)==1,(p,a[:80],s.count(a)); s=s.replace(a,b,1)
    open(p,'w').write(s)
sub('crates/client/src/logic/balance_sim.rs',[
('''        "the Plumbless is not simulated"
    );
''','''        "the Plumbless is not simulated"
    );
    assert!(
        rows.iter().filter(|r| r.level > 66).count() >= 4,
        "the Eaves are not simulated"
    );
'''),
('        ("assayer", 59..=64),\n    ] {','''        ("assayer", 59..=64),
        ("dustkin", 67..=72),
        ("douser", 67..=72),
        ("swathe", 67..=72),
        ("castor", 67..=72),
        ("pincushion", 67..=72),
        ("quarterjack", 67..=72),
    ] {'''),
('fn slackwater_and_plumbless_kinds_fit_their_levels','fn kinds_above_the_cap_fit_their_levels'),
('/// the Plumbless, 59-66) are','/// the Plumbless, 59-66, and the Eaves, 67-74) are'),
('for level in [1u16, 5, 10, 16, 24, 32, 40, 50, 58, 64] {','for level in [1u16, 5, 10, 16, 24, 32, 40, 50, 58, 64, 72] {'),
('for level in [5, 10, 16, 24, 30, 38, 46, 50, 58, 64] {','for level in [5, 10, 16, 24, 30, 38, 46, 50, 58, 64, 72] {'),
])
sub('crates/client/data/balance.json',[('"lodehulk", "splicer"]','"lodehulk", "splicer", "dustkin", "douser", "swathe", "castor", "pincushion", "quarterjack"]')])
sub('crates/sim/src/dusk.rs',[('const STRAYS: [&str; 14]','const STRAYS: [&str; 16]'),('    "lodehulk",\n];','    "lodehulk",\n    "castor",\n    "pincushion",\n];')])
