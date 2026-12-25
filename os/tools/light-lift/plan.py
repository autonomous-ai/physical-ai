"""What each machine plays: ("feelings", its lights), each light one lamp, or ("hour", its calls), each the first on its lamp."""

LIGHTS = [["white:3", "white:4"], ["white:5", "warm:4"], ["warm:5", "blue:4"]]
HOUR = [["name:white:3", "near:warm:2", "name:red:5"], ["name:orange:1", "near:yellow:4", "name:green:3"], ["name:cyan:5", "near:blue:2", "name:pink:4"]]


def plan(machine):
    return ("feelings", LIGHTS[machine]) if machine < len(LIGHTS) else ("hour", HOUR[machine - 5])
