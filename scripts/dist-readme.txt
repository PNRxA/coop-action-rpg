coop-action-rpg (working title) - a co-op 2D action RPG
=======================================================

START THE GAME
  Windows : double-click coop-action-rpg.exe. Windows SmartScreen may say "Windows protected
            your PC" because the build is not code-signed: click "More info" -> "Run anyway".
  Linux   : run ./coop-action-rpg.x86_64 (chmod +x it first if your unzip tool lost the flag).
  macOS   : (11 or later) unzip, move the .app to Applications, then right-click it -> Open -> Open (the
            build is not notarised). If macOS says the app "is damaged", run once in Terminal:
                xattr -cr /Applications/coop-action-rpg.app
            then open it again.

  Keep every file of the folder together (the .pck and the coop_client library are the game).

PLAY WITH FRIENDS WITH A CODE
  One of you: Play -> a character -> Play -> Host online -> Start hosting. The code is in the feed
  and in the Party window (P). The others: Join with code. The host has to stay in the game. Whoever
  has the code can come in, and host and guests can see each other's IP address. To hide yours, tick
  "Hide my IP address (slower)" where you start hosting or type the code: everything goes through
  the online server then. A host who hides hides everyone's address, a guest their own.

PLAY WITH FRIENDS ON A SERVER
  1. One person runs the relay server (coop-server, a separate download), or you use a hosted
     one. Default port: 7777.
  2. Everyone starts the game (Play -> pick or create a character -> Play -> Join by server
     address), enters the same address and world code, and presses Join world ("New world here"
     makes up a code to share). Addresses look like:
         ws://203.0.113.7:7777       (a server on a home PC or VPS, port forwarded/open)
         wss://relay.example.com     (a server behind a TLS reverse proxy)
     A bare "host:port" means ws://host:port.
  3. Players can drop in and out at any time; the world code is just a name you agree on.

  "Solo" needs no server.

CONTROLS (keyboard / gamepad)
  Move A/D or arrows | Jump Space/Z (A) | Slash J/X (X) | Dash K/C/Shift (RB)
  Tonic Q (Y) | Inventory Tab/I | Pause menu Esc (Start) | Map M | Interact Up | Revive hold E
  Ping G (LB) | Emote wheel T (L3) | Chat Enter | Inspect player V
  Every binding can be changed in Settings -> Controls.

SAVES
  Characters and settings are stored per user, not next to the game:
    Windows : %APPDATA%\Godot\app_userdata\coop-action-rpg\
    Linux   : ~/.local/share/godot/app_userdata/coop-action-rpg/
    macOS   : ~/Library/Application Support/Godot/app_userdata/coop-action-rpg/
  Logs are in the logs/ folder there. player_key.json is how servers recognise you: copy it
  along with your characters when you move to another computer, and give it to nobody.

LICENCES
  THIRD_PARTY.txt has the licences of the software of others in this package: the Godot engine,
  its fonts, and the libraries the game is built with. (macOS: also in the .app, under
  Contents/Resources.)
