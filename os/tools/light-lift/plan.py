"""What each machine plays: ("feelings", its lights), each light one lamp, or ("hour", its calls), each the first on its lamp."""

LIGHTS = [["warm:1", "white:1"], ["white:2", "blue:2"], ["white:4", "warm:4"], ["warm:1", "white:2"], ["white:4", "blue:2"]]
HOUR = [["name:white:3", "near:warm:2", "name:red:5"], ["name:orange:1", "near:yellow:4", "name:green:3"], ["name:cyan:5", "near:blue:2", "name:pink:4"]]
OLD = (3, 4)          # these machines play the build before


def plan(machine):
    return ("feelings", LIGHTS[machine]) if machine < 5 else ("hour", HOUR[machine - 5])
