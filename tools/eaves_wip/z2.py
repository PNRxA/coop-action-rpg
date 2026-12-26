from lib import *
def the_landing():
    z=Z("the_landing","The Landing",84,40,(-530,-400),68,[
     "The Landing: up one flight, down the other, and in between a floor where somebody has kept a light",
     "on. Nan Tallow minds it. No fights. The roof comes down to the floor on both sides; under it two lofts,",
     "one up a stair of daylight, one that only the landing light shows the way to.",
     "Clear for people: Nan at (45,26), Whisk (later) at (49,26)."])
    C=z.carve;R=z.rock;P=z.put
    for i in range(0,15):                 # the gable
        x0,x1=2+i*2,81-i*2
        C(x0,19-i,x1,19-i)
    C(2,20,81,26)
    z.exit(1,"long_rope",2,0,30,1,32); z.exit(2,"covered_rooms",1,82,28,83,30)
    C(2,27,21,32); C(63,27,81,30)
    for i,x in enumerate(range(10,22,2)): R(x,32-i,x+1,33)    # up, to the landing (floor 27)
    for i,x in enumerate(range(63,69,2)): R(x,28+i,x+1,33)    # and down
    R(0,33,83,39); R(63,31,83,39)
    # lofts under the slopes
    R(6,17,21,18); z.plank(22,25,17)
    R(62,16,77,17); z.plank(58,61,16)
    P(6,32,'spawn')
    P(4,32,"sign The Landing.\\nPlease wipe your feet. Then sit.")
    z.props(32,(8,"hat_stand"))
    z.props(26,(31,"sheeted_table"),(35,"book_stack"),(41,"sheeted_armchair"),(59,"hat_stand"))
    P(26,26,'waypoint'); P(54,26,'shrine')
    z.place(38,26,'station campfire')
    P(47,26,'wakelamp 4 -2 14 10 12')
    z.dust(52,55,24); z.dust(57,60,21); z.dust(53,56,18)
    z.place(26,26,'shaft 9 9')
    z.dust(27,30,24); z.dust(31,34,21);
    z.dust(26,29,19)
    P(20,16,'chest'); z.props(16,(17,"loft_trunk"),(8,"linen_pile"))
    P(70,15,'pot'); P(71,15,'pot'); z.props(15,(66,"great_reel"),(72,"jar_of_buttons"))
    P(74,30,"sign The Covered Rooms. Mind the chairs.\\nSome of them mind you.")
    z.props(30,(71,"loft_trunk")); P(78,30,'deco lantern')
    P(23,26,'deco mushrooms')
    z.note("place 45 26 npc nan"); z.note("place 49 26 npc whisk")
    z.nodes=[(69,15,"beeswort"),(13,16,"button_tin")]
    z.props(25,(43,"stopped_clock")); z.props(24,(39,"nailed_note"),(34,"slatted_hatch"),(56,"slatted_hatch"))
    z.hangs(8,(30,"clock_weight"),(48,"hung_coat"),(52,"clock_weight"),(38,"pendulum")); z.hang(21,12,"hung_coat")
    z.lamp(33,26,"stand"); z.lamp(57,26,"stand"); z.lamp(3,20,"hang"); z.lamp(80,20,"hang"); z.lamp(60,11,"hang")
    return z

def covered_rooms():
    z=Z("covered_rooms","The Covered Rooms",146,70,(-430,-420),69,[
     "The Covered Rooms: three rooms of somebody's furniture, each piece as big as a house, all of it put under",
     "sheets. Up the good armchair and out over its back; down the dresser and along the dining table; in under",
     "the bed and up behind it. In every piece there is a hollow, and in most of the hollows stands a lamp.",
     "Under the table, off the way, stairs go down to the good parlour, where nobody was allowed to sit.",
     "Clear for people: Whisk at (56,49), beside the dresser."])
    C=z.carve;R=z.rock;P=z.put
    # A, the parlour: in at the floor, out over the back of the armchair.
    C(3,12,42,49); C(12,9,34,11)
    z.exit(1,"the_landing",2,0,47,1,49); C(2,47,2,49)
    R(10,47,15,49)                         # a footstool
    R(18,41,36,43)                         # the seat
    R(22,35,36,36)                         # the arm
    R(35,20,46,49)                         # the back
    R(3,30,9,31); R(3,12,5,17)             # a mantelpiece
    C(43,17,46,19)
    # B, the dining room: in high, over the dresser.
    C(47,8,94,49); C(60,5,82,7)
    R(47,20,52,49)                         # the dresser
    R(60,36,84,37); R(62,38,63,49); R(81,38,82,45)   # the table
    R(68,33,74,35); R(70,31,72,32)         # a tureen
    R(69,18,77,20); R(72,5,73,7)           # what hangs over it
    R(90,8,94,22)
    # C, the bedroom: in low, out high.
    C(95,46,97,49); C(98,10,139,49); C(108,7,130,9)
    R(104,41,131,43); R(102,38,103,43)     # the bed
    R(122,38,128,40)                       # its pillow
    R(129,30,131,43)                       # its head
    R(98,18,105,20)                        # the top of a wardrobe
    C(140,18,145,25); R(140,26,145,69)
    z.exit(2,"rafter_walk",1,144,23,145,25)
    # The good parlour.
    C(66,50,69,54); C(50,55,86,65); C(56,53,63,54); C(72,53,80,54)
    # --- A
    P(5,49,'spawn'); P(8,49,"sign The Covered Rooms. Do not sit, do\\nnot lift, do not ask what is under it.")
    z.props(46,(12,"book_stack"))
    z.plank(15,17,44); z.plank(18,20,38)
    P(20,49,'enemy swathe'); P(26,49,'enemy dustkin'); P(33,49,'pot'); P(32,49,'pot'); P(31,49,'chest')
    P(26,40,'enemy dustkin'); P(32,40,'wakelamp -21 -5 25 16 13')
    z.props(40,(23,"button_pile"))
    z.dust(25,28,32); z.dust(20,23,29); z.plank(26,29,26); z.dust(31,33,23)
    z.dust(13,16,30)
    z.props(34,(30,"linen_pile"))
    # --- B
    z.props(19,(49,"stopped_clock"))
    for i,y in enumerate(range(23,48,3)): z.plank(53,56 if i%2 else 55,y)
    P(80,35,'enemy pincushion',True)
    z.props(49,(59,"sheeted_armchair"))
    z.place(77,35,'shaft 14 16 15 0 9')
    z.dust(80,83,33); z.dust(86,89,30); z.dust(80,83,27); z.dust(84,87,24); z.dust(79,81,21)
    P(75,17,'chest'); P(71,17,'deco lantern')
    P(87,49,'wakelamp -2 0 10 14 9')
    z.dust(91,94,47); z.dust(85,88,44); z.dust(91,94,41); z.dust(85,88,38)
    z.props(49,(74,"loft_trunk"),(78,"great_reel"))
    P(83,49,"sign Under here: the good parlour.\\nNobody was ever allowed in it.")
    # stairs to the parlour
    z.plank(66,67,51); z.plank(68,69,54); z.plank(64,66,57); z.plank(68,70,60); z.plank(64,66,63)
    z.note("The good chair in the good parlour. Look, by all means.")
    z.note("place 77 65 miniboss wingchair")
    z.props(65,(84,"hat_stand"),(53,"sheeted_table"))
    z.props(61,(75,"nailed_note"),)
    # --- C
    P(100,49,"sign Under the bed. It has been a long\\ntime since anybody looked.")
    z.plank(98,99,47); z.plank(100,101,44); z.plank(98,99,41)
    P(108,49,'enemy dustkin'); P(117,49,'enemy swathe'); z.props(49,(113,"broken_toy"),(121,"loft_trunk"))
    P(127,49,'wakelamp 5 0 8 22 10')
    z.dust(135,138,47); z.dust(132,134,44); z.dust(136,139,41); z.plank(132,134,38); z.dust(136,139,35); z.dust(132,135,32)
    z.plank(134,137,28)
    P(112,40,'enemy dustkin'); P(118,40,'enemy pincushion')
    z.place(114,40,'shaft 15 14 15 7 9')
    z.dust(123,126,35); z.dust(119,121,33); z.dust(125,128,32)
    z.plank(108,118,28)
    P(110,27,'pot'); P(112,27,'pot')
    P(100,17,'crate'); P(102,17,'pot')
    P(142,25,'deco lantern')
    z.nodes=[(33,34,"button_tin"),(93,49,"beeswort"),(108,40,"heartwood_beam"),(61,65,"rain_bath")]
    z.hangs(14,(8,"hung_coat"),(16,"clock_weight"),(30,"clock_weight"),(12,"cobweb_corner")); z.hang(28,46,"cobweb_corner")
    z.hangs(12,(49,"cobweb_corner"),(56,"clock_weight"),(66,"hung_coat"),(84,"clock_weight"),(88,"hung_coat"))
    z.hang(64,40,"cobweb_corner"); z.hang(72,40,"clock_weight")
    z.hangs(12,(98,"cobweb_corner"),(107,"hung_coat"),(118,"clock_weight"),(127,"pendulum"),(134,"clock_weight"))
    z.hangs(58,(50,"cobweb_corner"),(60,"clock_weight"),(82,"hung_coat"))
    z.note("place 56 49 npc whisk")
    return z

if __name__=="__main__":
    for f in (the_landing,covered_rooms):
        z=f(); z.write(); show(z)
