from lib import *
def rafter_walk():
    z=Z("rafter_walk","The Rafter Walk",158,70,(-270,-440),70,[
     "The Rafter Walk: tie beams over the longest drop in the house. Daylight comes in through the slats and",
     "walks along with the sun: walk with it. Then three wakelamps, each good for as far as the next one;",
     "over them an old high road for whoever can read a clock; then two lights that meet in the middle, and",
     "part again. Nets below every gap, with a way back up at the near end. Under the third beam its king post",
     "stands on the floor, and one side of it isn't wood: the way down to the Lumber Room."])
    C=z.carve;R=z.rock;P=z.put
    C(2,14,155,45); C(20,10,60,13); C(64,8,104,13)
    C(10,46,106,59)
    R(2,14,8,20)
    z.exit(1,"covered_rooms",2,0,27,1,29)
    z.exit(2,"clock_case",1,156,27,157,29)
    R(2,30,20,59)                          # the sill
    R(49,30,63,32); R(54,33,58,45); R(55,46,57,53)   # the second beam and its post
    R(76,30,78,34); R(91,30,93,34)         # two pegs
    R(106,30,118,59)                       # the third, on its king post
    R(119,46,157,59)
    R(142,30,155,45)                       # the far sill
    # trusses overhead: the rafters themselves
    for i in range(5): R(36+i*3,10+i,39+i*3,11+i); R(76-i*3,10+i,79-i*3,11+i)
    # the loft of the lodger, top right
    C(126,6,153,14); R(126,15,148,17); R(120,14,125,17)
    # --- the sill
    P(4,29,'spawn'); P(10,29,'shrine')
    P(15,29,"sign The Rafter Walk. The light goes over\\nand comes back. Walk with it.")
    z.props(29,(7,"hat_stand"),(13,"book_stack"))
    z.place(18,31,'shaft 10 14 sweep 22 21')
    z.dust(21,48,30)
    # nets
    z.plank(21,47,45); z.plank(64,105,45)
    for x in (21,64): 
        z.plank(x+4,x+6,42); z.plank(x,x+2,39); z.plank(x+4,x+6,36); z.plank(x,x+2,33)
    for x in (119,): 
        z.plank(x+4,x+6,43); z.plank(x,x+2,40); z.plank(x+4,x+6,37); z.plank(x,x+2,34); z.plank(x+4,x+6,32); 
    # --- second beam
    P(55,29,'enemy castor'); z.props(29,(52,"loft_trunk"))
    P(59,29,"sign Three lamps, all of them cold.\\nEach is good for one more.")
    P(62,29,'wakelamp 2 1 12 9')
    z.dust(66,68,30); z.dust(72,74,30)
    P(77,29,'wakelamp -13 1 27 9'); z.dust(81,83,30); z.dust(87,89,30)
    P(92,29,'wakelamp -13 1 27 9'); z.dust(96,98,30); z.dust(102,104,30)
    P(107,29,'wakelamp -13 1 12 9')
    # the high road
    z.plank(58,61,27); z.plank(62,65,24); z.plank(66,71,21)
    z.place(72,24,'shaft 9 10 14 0 8'); z.dust(73,79,21)
    z.place(82,24,'shaft 9 10 14 7 8'); z.dust(82,88,21)
    R(92,21,100,22); P(95,20,'chest'); P(93,20,'pot')
    P(70,20,'pot')
    # --- third beam
    P(112,29,'enemy castor'); P(116,29,'enemy douser')
    P(110,29,"prop hat_stand")
    z.place(117,31,'shaft 10 14 sweep 8 13'); z.place(134,31,'shaft 10 14 sweep -8 13')
    z.dust(119,141,30)
    # --- far sill
    P(148,29,"sign The Clock Case. It has been nine\\nfor longer than there has been a nine."); P(152,29,'deco lantern')
    P(144,29,'enemy castor'); P(51,29,'enemy dustkin'); P(150,29,'enemy dustkin')
    z.plank(149,151,27); z.plank(153,155,24); z.plank(149,151,21); z.plank(153,155,18)
    z.g[15][149]=z.g[15][150]='.'; 
    z._r(149,15,155,17,'.'); 
    z.note("The Lodger's loft. Everything in it belongs to somebody else.")
    z.note("place 134 12 miniboss housemartlet")
    z.props(14,(129,"linen_pile"),(145,"button_pile"))
    # --- the floor
    z.props(59,(28,"sheeted_table"),(44,"sheeted_armchair"),(84,"sheeted_table"),(97,"loft_trunk"))
    P(36,59,'enemy dustkin'); P(76,59,'enemy dustkin'); P(90,59,'enemy swathe')
    z.plank(66,68,57); z.plank(70,72,54); z.plank(66,68,51); z.plank(70,72,48)
    P(23,59,'chest'); P(25,59,'pot')
    z.secret(106,57,107,59)
    C(108,54,116,59); C(110,60,113,69); z.exit(3,"lumber_room",1,110,67,113,69)
    P(101,59,"prop nailed_note")
    P(115,59,"prop jar_of_buttons")
    z.nodes=[(50,59,"heartwood_beam"),(61,59,"rain_bath"),(99,20,"beeswort"),(154,29,"button_tin")]
    z.hangs(16,(12,"hung_coat"),(18,"clock_weight"),(84,"clock_weight"),(100,"hung_coat"),(110,"clock_weight"),(116,"clock_weight"))
    z.hangs(8,(126,"cobweb_corner"),(138,"clock_weight"),(150,"hung_coat"))
    z.hang(52,36,"clock_weight"); z.hang(60,36,"hung_coat"); z.hang(77,38,"clock_weight"); z.hang(92,38,"clock_weight")
    z.hang(133,20,"hung_coat"); z.hang(141,20,"clock_weight"); z.hang(108,56,"cobweb_corner")
    z.props(59,(32,"loft_ladder"),(56,"book_stack"),(81,"great_reel"),(104,"loft_ladder"))
    z.lamp(2,24,"hang"); z.lamp(50,29,"stand"); z.lamp(114,29,"stand"); z.lamp(48,59,"stand"); z.lamp(94,59,"stand"); z.lamp(139,14,"stand")
    return z
def lumber_room():
    z=Z("lumber_room","The Lumber Room",76,42,(-200,-350),71,[
     "The Lumber Room: what was put away first, at the back, where nobody goes. Shelf over shelf of things that",
     "were loved: a hobby-horse, a ball of thread, a small coat. One slit of daylight finds the way up them. The",
     "Tallboy has been told to keep it all shut, and keeps it."])
    C=z.carve;R=z.rock;P=z.put
    C(6,0,9,32); C(4,18,14,33)
    z.exit(1,"rafter_walk",3,6,0,9,2)
    C(4,18,71,33); C(20,8,66,17); C(30,6,54,7); C(67,12,71,17)
    for i,y in enumerate(range(5,33,3)): z.plank(6,7,y) if i%2 else z.plank(8,9,y)
    # shelves, right and left
    R(60,22,71,23); z.plank(56,59,25)
    R(20,16,31,17); R(20,8,21,15)
    R(66,12,71,14)
    z.place(45,33,'shaft 12 26')
    z.dust(46,49,31); z.dust(51,54,28)
    z.dust(46,49,22);
    z.dust(52,55,25); z.dust(45,47,19); z.plank(36,42,17); z.plank(32,34,16)
    P(66,21,'chest'); P(25,15,'chest')
    P(11,33,'spawn')
    P(15,33,"sign The Lumber Room.\\nPut away first. Missed longest.")
    z.props(33,(23,"broken_toy"),(27,"loft_trunk"),(31,"sheeted_armchair"),(63,"sheeted_table"),(58,"great_reel"),(69,"hat_stand"),(36,"book_stack"))
    z.props(21,(62,"nailed_note"),(69,"linen_pile"),(70,"jar_of_buttons"))
    z.props(15,(23,"broken_toy"),(28,"linen_pile"),(30,"jar_of_buttons"))
    z.props(29,(17,"slatted_hatch"),(39,"stopped_clock"))
    z.hangs(20,(11,"hung_coat"),(16,"clock_weight"),(26,"hung_coat"),(63,"hung_coat"),(65,"clock_weight"),(68,"hung_coat"))
    z.hangs(10,(22,"cobweb_corner"),(34,"clock_weight"),(38,"hung_coat"),(58,"pendulum"),(62,"clock_weight"))
    P(25,33,'enemy dustkin'); P(35,33,'enemy pincushion')
    z.note("It has a drawer for everything, and has shut every one.")
    z.note("place 50 33 miniboss tallboy")
    z.nodes=[(19,33,"heartwood_beam")]
    z.lamp(34,33,"stand"); z.lamp(66,33,"stand"); z.lamp(64,21,"stand")
    return z
if __name__=="__main__":
    for f in (rafter_walk,lumber_room):
        z=f(); z.write(); show(z)
