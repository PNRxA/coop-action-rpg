from lib import *
import math
def disc(z,cx,cy,r,c):
    for y in range(z.h):
        for x in range(z.w):
            if (x-cx)**2+(y-cy)**2<=(r+.3)**2: z.g[y][x]=c
def clock_case():
    z=Z("clock_case","The Clock Case",96,118,(-100,-440),72,[
     "The Clock Case: up the inside of a clock that stopped at nine. Its weights hang where they stopped and are",
     "ledges now; daylight comes in through the keyhole and the seams of the door, by the hour, and once,",
     "half-way, goes to and fro like the pendulum did. Behind the dial a shrine; then the works, two halls of",
     "them, each shut until its foes are down, and out at the side. The pendulum itself has a room below."])
    C=z.carve;R=z.rock;P=z.put
    z.exit(1,"rafter_walk",2,0,107,1,109); C(2,104,15,109); C(4,100,13,103)
    C(16,40,46,109)
    # the case: mouldings along the walls
    for y in (100,84,68,52): R(16,y,16,y+1); R(46,y,46,y+1)
    # 1: plank, weight, clocked light
    z.plank(20,23,107); R(26,104,31,107); R(28,40,29,40)
    z.dust(33,36,101); z.dust(39,42,98); z.dust(33,36,95)
    R(24,92,30,95)
    # 2: a lamp on the weight, up to the left
    z.dust(19,22,89); z.dust(25,28,86); z.dust(19,22,83)
    z.plank(17,21,80)
    # 3: the light that swings: up along with it
    z.dust(23,26,78); z.dust(28,31,76); z.dust(33,36,74); z.dust(38,41,72)
    R(41,69,46,71)
    # 4: two lights and one clock
    z.dust(35,38,66); z.dust(29,32,63); z.plank(33,37,60); z.dust(27,30,57); z.dust(21,24,54)
    R(16,51,20,53)
    # 5: a lamp to the top
    z.dust(23,26,48); z.dust(29,32,45); z.dust(35,38,42)
    # a cupboard in the wall, behind a board that isn't one
    C(5,45,13,50); z.secret(14,48,15,50)
    # the dial
    disc(z,29,24,14,'.')
    R(15,35,44,39); C(33,35,38,39)
    R(29,12,29,20)                         # the minute hand, straight up
    z.plank(18,28,24)                      # the hour hand: nine
    C(39,30,48,34); z.plank(33,35,39); z.plank(36,38,37)
    # the works, first hall
    C(47,12,92,34); C(54,8,84,11)
    disc(z,58,14,3,'#'); disc(z,70,20,4,'#'); disc(z,82,13,3,'#')
    R(82,8,84,31)
    C(82,32,84,34)
    C(86,35,92,60)                         # down
    # second hall
    C(50,45,92,60); C(48,50,54,60)
    disc(z,72,48,4,'#'); disc(z,62,52,2,'#')
    R(56,45,58,57)
    for i,y in enumerate(range(37,60,3)): z.plank(86,88,y) if i%2 else z.plank(90,92,y)
    C(48,61,53,78); C(48,72,93,78)
    for i,y in enumerate(range(64,78,3)): z.plank(48,49,y) if i%2 else z.plank(52,53,y)
    z.exit(2,"last_shutter",1,94,76,95,78); 
    # the pendulum's room
    C(56,88,92,109); C(62,86,86,87); C(47,106,55,109)
    # --- things
    P(4,109,'spawn'); P(7,109,"sign The Clock Case. Mind the weights.\\nThey have been about to drop since nine.")
    P(38,109,'enemy quarterjack'); P(23,109,'enemy dustkin'); z.props(109,(43,"loft_trunk"))
    z.place(32,102,'shaft 12 10 14 0 8')
    P(27,91,'wakelamp -9 0 11 12 9')
    z.place(19,79,'shaft 9 9 sweep 15 18')
    z.g[0][0]='#'
    P(44,68,'enemy douser'); P(6,50,'chest'); P(16,50,'deco rocks'); P(17,50,'deco rocks'); P(8,50,'pot'); z.props(50,(11,"nailed_note"))
    P(22,34,'pot') if False else None
    z.place(28,68,'shaft 12 8 14 0 8'); z.place(20,58,'shaft 12 7 14 7 8')
    P(19,50,'wakelamp 3 0 18 12 9')
    P(24,34,'shrine'); 
    P(41,34,"sign The works. They strike every four\\nseconds. Count, then go.")
    z.props(34,(20,"stopped_clock")); 
    # hall 1
    P(56,34,'enemy quarterjack'); P(64,34,'enemy quarterjack'); P(71,34,'enemy castor'); P(77,34,'enemy pincushion')
    P(83,34,'gate room=30 latch')
    # hall 2
    P(80,60,'enemy quarterjack'); P(74,60,'enemy quarterjack'); P(68,60,'enemy swathe'); P(63,60,'enemy dustkin')
    P(57,60,'gate room=28 latch')
    P(60,78,'enemy dustkin'); 
    P(88,78,"sign The Last Shutter.\\nIt sweeps. Let it finish its sentence."); P(91,78,'deco lantern')
    z.note("The pendulum. It has a face, and it has not stopped.")
    z.note("place 76 109 miniboss halfpast")
    z.nodes=[(11,109,"heartwood_beam"),(9,50,"beeswort"),(50,34,"button_tin"),(76,78,"rain_bath")]
    z.hangs(20,(24,"clock_weight"),(35,"clock_weight"));
    z.hangs(42,(17,"cobweb_corner"),(22,"clock_weight"),(43,"clock_weight")); z.hang(29,97,"clock_weight")
    z.hangs(10,(56,"clock_weight"),(64,"pendulum"),(76,"clock_weight"),(66,"clock_weight")); z.hang(88,14,"clock_weight")
    z.hangs(47,(60,"clock_weight"),(80,"clock_weight"),(84,"pendulum")); z.hang(50,50,"clock_weight")
    z.hangs(74,(60,"hung_coat"),(70,"clock_weight"),(84,"clock_weight"),(55,"cobweb_corner"))
    z.hangs(90,(56,"cobweb_corner"),(68,"clock_weight"),(82,"clock_weight"),(90,"hung_coat"))
    z.props(109,(58,"great_reel"),(89,"book_stack")); z.props(78,(66,"loft_trunk"),(72,"stopped_clock")) 
    z.props(34,(27,"jar_of_buttons"),(66,"great_reel")); z.props(60,(90,"loft_ladder"))
    z.lamp(14,104,"hang"); z.lamp(18,109,"stand"); z.lamp(27,103,"stand"); z.lamp(45,68,"stand"); z.lamp(30,34,"stand"); z.lamp(52,34,"stand"); z.lamp(79,34,"stand"); z.lamp(84,60,"stand"); z.lamp(59,60,"stand"); z.lamp(64,78,"stand"); z.lamp(72,109,"stand")
    return z
def last_shutter():
    z=Z("last_shutter","The Last Shutter",78,44,(30,-400),74,[
     "The Last Shutter: the room under the top of the house. Its arena (43 tiles, the walls 344 px from the",
     "middle: `ai.boss.arena_half` in enemies.json) has three wakelamps, each with a pool of light nine tiles",
     "wide and two ledges of dust in it; the Caretaker's sheet spares whoever stands in one. The gate seals",
     "while it is awake (rock above it: no shot goes over). In and out on the left."])
    C=z.carve;R=z.rock;P=z.put
    C(2,20,25,35); C(6,14,20,19); R(2,20,4,27)
    z.exit(1,"clock_case",2,0,33,1,35)
    C(26,33,28,35)
    C(29,9,71,35)
    for i in range(6): C(33+i*3,8-i,67-i*3,8-i)
    P(5,35,'spawn'); P(14,35,'shrine')
    P(20,35,"sign The Last Shutter. Somebody is\\nputting everything away. Everything.")
    P(27,35,'gate boss'); P(50,35,'enemy caretaker')
    for lx,x in ((35,31),(51,46),(65,61)):
        P(lx,35,f'wakelamp {x-lx} 0 9 9')
        z.dust(x,x+3,33); z.dust(x+5,x+8,30)
    z.props(35,(8,"linen_pile"),(11,"hat_stand"),(23,"loft_trunk"))
    for x in (40,45,50,55,60): P(x,10,'prop slatted_hatch')
    z.hangs(16,(8,"hung_coat"),(18,"clock_weight")); z.hang(23,24,"hung_coat"); z.hang(12,16,"pendulum")
    z.hangs(10,(31,"cobweb_corner"),(34,"clock_weight"),(66,"clock_weight"))
    z.air='"region": "eaves", "look": { "fight": 1.2, "edges": 0.3 }, '
    z.lamp(3,35,"stand"); z.lamp(25,35,"stand"); z.lamp(30,35,"stand"); z.lamp(70,35,"stand")
    return z
def great_balance():
    p="/home/user/wt-levels/godot/levels/great_balance.zone"
    s=open(p).read()
    if "exit 2 long_rope 1" in s: return
    s=s.replace("exit 1 long_plumb 2\n","exit 1 long_plumb 2\nexit 2 long_rope 1\n")
    s=s.replace("it is awake (rock above it: no shot goes over). In and out by the light shaft.","it is awake (rock above it: no shot goes over). In by the light shaft. In the right wall the way on: a\n// clear gate that opens when the Counterpoise is down, and the Long Rope behind it.")
    s=s.replace("legend D hollow 43 29 scale\n","legend D hollow 43 29 scale\nlegend E gate clear\n")
    L=s.split("\n"); g=L.index("grid")+1
    for y in (33,34,35):
        r=list(L[g+y]); 
        for x in range(72,76): r[x]='.'
        r[76]=r[77]='2'
        if y==35: r[73]='E'
        L[g+y]="".join(r)
    open(p,"w").write("\n".join(L))
if __name__=="__main__":
    for f in (clock_case,last_shutter):
        z=f(); z.write(); show(z)
    great_balance()
