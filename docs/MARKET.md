# The market and the friends' chest

Two stations in the hub for the players of one world, both kept by the server
([WORLD_STORE.md](WORLD_STORE.md)): what is in them stays while its owner is away and when the server
restarts. Protocol v23.

Code: `crates/protocol/src/market.rs` (what players are shown), `crates/server/src/store/market.rs`
(whose is what), client `logic/market.rs` (prices, limits, filters), `nodes/game/market.rs` (screens,
test hooks).

## The market

- **Browse**: what the others offer. The buttons above the list narrow it by kind, weapon class, rarity
  and level and sort it (cheapest, dearest, level, rarity); each press is the next choice, with Ctrl /
  LT the one before. The choices come from what is on offer and from `WeaponClass::ALL`, so new kinds
  and classes need nothing here. Details compare with what you wear. A price over three times the worth
  is asked twice.
- **Sell**: a stack from the bag with a fair price (80 % of its worth: more than Pell pays, less than he
  asks); choose the amount and the price. *Price to* halves or doubles it or sets the fair one, so no
  price is more than a few presses away.
- **My stall**: up to 12 listings. Take one back or change its price.
- **Sold**: the coins waiting for you, to take when you like (at most 100 million at a time), and the last 30 sales with buyer and time.

The seller can be anywhere, or not playing: the server sells. They read "Bea bought ..." in the feed when
they are here, and on joining "Sold at the market: 2 things. 340 coins wait for you there" until they
collect. After
30 days a listing nobody bought goes to its owner's letter box and from there into the bag.

## The friends' chest

- **Take**, **Put in**: one stack or some coins at a time, by anybody in the world; it holds 500 parcels. The
  line above the list sorts and filters it like the stash.
- **Gift**: for one player this world knows (the button above the list chooses). It never lies in the
  chest: it waits for them alone and is handed over when they next play.
- **Log**: the last 60 times somebody put in, took or left a gift (of a gift only that it was one).

Whose stash is whose stays as it was: the stash is one player's, for all their characters, on their own
machine. ([How it survives a crash](ARCHITECTURE.md#two-files-one-move).)

## Limits

| | |
| --- | --- |
| Price | 1 coin to 20 times the worth, at least 1000 and at most 500000 |
| Listings | 12 a player, 400 a world, 30 days |
| Chest | 500 parcels, 100 from one player, 512 KB (what a message with all of it can take, as before 0.5.2; about 1000 usual parcels); 20 gifts waiting from one player to another |
| Never on a stall | named gear (`balance.json` `market.named`): it is traded face to face, given as a gift or left in the chest ([NAMED_GEAR.md](NAMED_GEAR.md)) |
| Never leaves the bag | what an active quest still needs; items in `balance.json` `market.bound` (none today); what no game could have made ([WORLD_STORE.md](WORLD_STORE.md#what-a-client-accepts)) |
| Part of a stack | is counted out into a slot of its own first |

Sales between players pay no XP, and gear that came from another player teaches no Haggling when it is
sold to Pell: whoever bought it from him already learned from that. Two friends with any levels and
Haggling can't make coins at his stall (`logic/exploits.rs`).

## When it isn't there

Solo, offline, on a server started with `--no-store`, while its disk refuses writes, and for a player
whose key can't be saved, both screens say which of these it is and nothing leaves the bag.

## Nothing lost, nothing doubled

Every action is a request of [WORLD_STORE.md](WORLD_STORE.md#custody): `MarketList`, `MarketBuy`,
`MarketPrice`, `MarketCancel`, `MarketCollect` (`StoreOp`), `Put` and `Take` for the chest. The goods are
in the saved journal before it is sent, the server carries it out once, and what it hands over stays in
its record until the receiver's save has it. A sale (the listing gone, the coins in the till, the item on
its way) is one change of one file. Of two buyers the second is refused and has the coins back; so has one
whose seller changed the price in that moment.

## Tests

- `cargo test -p coop-server store`: every rule above on the server's record.
- `cargo test -p coop-client custody`: market and chest with either client, the server or a connection
  dying after every single step, and 2000 random stories of market days with several deaths each.
- `cargo test -p coop-client market`: prices, limits, filters, what stays in the bag.
- Smoke: `market` (away seller, killed server, two buyers at once, collecting), `market-crash` (real
  clients and the server killed at each step), `chest`, `market-input` (keys, gamepad, mouse), `market-one-hand`.
- Hooks: `--market-sell=ITEM:COUNT:PRICE,...` `--market-buy=N` `--market-collect` `--market-coins=N`
  `--chest-put=ITEM:COUNT` `--chest-take=N` `--chest-gift=NAME:ITEM:COUNT`
  `--market-crash=asked|saved` ([DEVELOPMENT.md](DEVELOPMENT.md#bots-and-self-tests)).
