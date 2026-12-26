from lib import *
def long_rope():
    z=Z("long_rope","The Long Rope",96,104,(-640,-400),67,[
     "The Long Rope: past the great scale, the line everything hangs from goes on up. Five floors, one",
     "over the other, with the rope through the middle of each. Light holds you here, and it is taught one",
     "kind at a time: a shaft that is always there, one that opens and shuts by the clock, then a wakelamp",
     "and a short run. Always with a floor right below. Half-way up a shrine; at the top, to the left, the",
     "bell-loft of the old bellpull."])
    R=z.rock; C=z.carve; P=z.put
    # Floor 0: in from the great scale.
    C(1,94,17,99); C(18,90,90,99); C(70,91,90,99)
    R(18,90,21,91)
    z.exit(1,"great_balance",2,0,97,1,99)
    # Floor 1.
    C(5,78,90,87); R(5,78,7,81)
    C(62,88,75,90)                     # the hole the still shaft falls through
    R(80,78,90,80); R(84,86,90,87)
    # Floor 2.
    C(5,59,90,69); C(5,70,18,77); C(26,57,40,58); C(50,57,68,58)
    C(41,70,62,75)                     # the pit under the first lamp's run
    R(5,59,8,62)
    # Floor 3.
    C(5,43,31,54); C(24,47,72,54); C(73,46,90,69); C(28,41,52,42)
    C(73,55,87,58)
    R(5,43,7,47)
    # Floor 4, the rope hall.
    C(8,24,84,37); C(20,21,70,23); C(8,38,24,54)
    C(33,38,63,43)                     # the pit of the relay
    R(46,38,51,43)
    # Floor 5, under the roof.
    C(9,8,93,19); C(68,20,82,37); C(24,6,54,7); R(9,8,12,10); R(86,8,93,13)
    z.exit(2,"the_landing",1,94,17,95,19)
    # The walls between.
    R(88,46,90,50)
    # planks round the rope
    for y,x in ((88,46),(55,46)): z._r(x,y,x+2,y+2,'.'); z.plank(x,x+2,y)
    z._r(46,20,48,20,'.'); z._r(46,21,48,22,'.'); z.plank(46,48,20)
    # --- floor 0
    P(5,99,'spawn'); P(9,99,"sign The Long Rope. It goes up.\\nNobody has ever asked how far.")
    z.props(99,(21,"great_reel"),(25,"button_pile"),(30,"linen_pile"),(80,"loft_trunk"),(88,"great_reel"))
    P(38,99,'enemy dustkin'); P(51,99,'enemy dustkin')
    P(58,99,"sign Where the light falls, dust holds.\\nWhere it doesn't, it is only dust.")
    P(84,99,'pot'); P(85,99,'pot')
    P(62,99,'shaft 14 14')
    z.dust(63,67,97); z.dust(69,73,94); z.dust(63,67,91); z.dust(71,74,91)
    # --- floor 1: left
    z.props(85,(87,"broken_toy")); P(89,85,'pot'); P(85,85,'crate')
    P(54,87,'enemy dustkin'); P(36,87,'enemy dustkin')
    z.props(87,(58,"hat_stand"),(43,"loft_trunk"),(30,"book_stack"))
    P(24,87,"sign This one minds the clock.\\nWhen it creaks, be somewhere else.")
    P(7,87,'shaft 13 20 14 0 8')
    z.dust(14,18,85); z.dust(8,12,82); z.plank(14,18,79); z.dust(8,12,76); z.dust(14,18,73)
    # --- floor 2: right
    P(24,69,'enemy dustkin'); z.props(69,(29,"sheeted_armchair"))
    P(34,69,"sign A lamp that minds nobody is cold.\\nTouch it, then run.")
    P(39,69,'wakelamp 2 1 23 9')
    z.dust(43,46,70); z.dust(50,53,70); z.dust(57,60,70)
    z.plank(41,42,73); z.plank(61,62,73)
    P(48,75,'pot'); P(50,75,'pot'); P(55,75,'enemy dustkin')
    P(64,69,'wakelamp -23 1 23 9')
    P(71,69,'wakelamp 2 0 16 14 10')
    z.dust(75,78,67); z.dust(81,84,64); z.plank(77,80,61); z.dust(74,77,58)
    z.props(69,(86,"linen_pile")); P(89,69,'crate')
    # --- floor 3: left. The shrine by the stairs, nobody near it.
    P(64,54,'shrine'); z.props(54,(69,"loft_ladder"),(58,"hat_stand"))
    P(36,54,'enemy dustkin'); P(30,54,'enemy douser')
    z.props(54,(42,"sheeted_table"),(27,"book_stack"))
    P(26,54,"sign Two lights, one clock.\\nOne opens when the other shuts.")
    P(8,54,'shaft 8 9 14 0 8'); z.place(16,45,'shaft 9 8 14 7 8')
    z.dust(11,14,52); z.dust(9,12,49); z.plank(14,18,46); z.dust(19,22,43); z.dust(17,20,40)
    # --- floor 4: right, over the relay
    z.props(37,(27,"sheeted_armchair"))
    P(31,37,'wakelamp 2 1 13 10'); z.dust(35,38,38); z.dust(42,44,38)
    P(48,37,'wakelamp -5 1 18 12'); z.dust(54,57,38); z.dust(60,62,38)
    z.dust(43,46,35); z.dust(49,52,32); z.plank(42,46,29); P(44,28,'chest')
    P(65,37,'wakelamp -13 1 12 10')
    z.plank(33,34,41); z.plank(44,45,41); z.plank(52,53,41); z.plank(62,63,41)
    P(39,43,'pot'); P(57,43,'pot'); P(58,43,'crate')
    P(68,37,'enemy douser'); P(76,37,'enemy dustkin')
    z.props(37,(82,"loft_trunk"))
    P(69,37,'shaft 13 20')
    z.dust(75,79,35); z.dust(70,73,32); z.dust(76,79,29); z.dust(70,73,26); z.dust(76,79,23); z.dust(70,72,21)
    # --- floor 5
    P(88,19,"sign The Landing.\\nSomebody has left a light on."); P(85,19,'deco lantern')
    z.props(19,(63,"loft_trunk"),(57,"great_reel"),(14,"linen_pile")); P(60,19,'pot')
    # the rope, through everything
    rope(z,47,6,99)
    z.note("The bell-loft. A tassel the size of a calf, on the end of a rope that goes nowhere any more.")
    z.note("place 26 19 miniboss bellpull")
    z.nodes=[(77,99,"heartwood_beam"),(86,85,"beeswort"),(54,54,"button_tin"),(38,19,"rain_bath")]
    # what hangs and leans about
    z.hang(14,95,"hung_coat")
    z.hang(24,92,"clock_weight"); z.hang(56,80,"hung_coat"); z.hang(34,80,"clock_weight"); z.hang(73,60,"cobweb_corner")
    z.hang(26,60,"cobweb_corner"); z.hang(67,60,"clock_weight"); z.hang(33,48,"clock_weight"); z.hang(60,48,"hung_coat")
    z.hang(8,26,"cobweb_corner"); z.hang(26,26,"pendulum"); z.hang(62,26,"clock_weight"); z.hang(56,26,"hung_coat")
    z.hang(24,8,"cobweb_corner"); z.hang(36,8,"clock_weight"); z.hang(58,9,"clock_weight"); z.hang(16,9,"hung_coat")
    z.props(19,(32,"loft_ladder"),(20,"book_stack")); z.props(97,(43,"nailed_note"))
    z.lamp(34,99,"stand"); z.lamp(56,99,"stand"); z.lamp(40,87,"stand"); z.lamp(21,69,"stand"); z.lamp(67,69,"stand")
    z.lamp(52,19,"stand"); z.lamp(91,14,"hang")
    return z
def rope(z,x,y0,y1):
    y=y0
    while y<=y1:
        if z.g[y][x] in '#=': y+=1; continue
        e=y
        while e+1<=y1 and z.g[e+1][x] not in '#=': e+=1
        ys=list(range(y,e-1,3))
        if e-y>=2 and ys[-1]!=e-2: ys.append(e-2)
        for i in ys:
            while z.g[i][x]!='.': i-=1
            z.put(x,i,'prop great_rope')
        y=e+1
if __name__=="__main__":
    z=long_rope(); z.write(); show(z)
