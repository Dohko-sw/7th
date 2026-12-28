"""Writes the character editor's catalogue: crates/seventh-proto/src/wardrobe.tsv and people.tsv.

    python -I tools/online/wardrobe.py <menyoo-wardrobe.tsv> <peds.txt> <wardrobe_catalog.inc>

wardrobe.tsv  item hash, slot number, F/M/U, French name (the slots: crates/seventh-proto/src/look.rs)
people.tsv    model hash, F/M, French name

The item list is Menyoo DX12's (joeplenty, MIT), the people list and the tattoos are Kerosene's (ACDevkit, MIT):
see crates/seventh-proto/LICENSE-WARDROBE.txt.
"""

import collections
import json
import pathlib
import re
import sys

OUT = pathlib.Path(__file__).resolve().parents[2] / "crates/seventh-proto/src"

# Category hash -> slot number.
SLOT = {
    "864b03ae": 0, "83bc550a": 1, "44d2709f": 2, "1a19ee85": 2, "129c4311": 2, "9925c067": 3, "d49a5421": 4,
    "7505ef42": 5, "b7174333": 6, "3f50f104": 6, "1b3e549c": 7, "690ffee0": 7, "b82d0dba": 8, "70d4be6a": 8,
    "485ee834": 8, "e067789f": 9, "1d4c528a": 10, "917311a8": 10, "a0e3ab7f": 10, "a997270c": 11,
    "768bc00a": 11, "d7c6badd": 12, "777ec6ef": 12, "eabe0032": 13, "7fe84e9e": 14, "9ee0c21a": 15, "a0d27180": 15,
}

# The garment, longest first: its French name, m/f, plural.
GARMENT = [
    ("Hair Color", ("Couleur", "f", 0)), ("Hairstyle", ("Coiffure", "f", 0)), ("Pencil Beard", ("Barbe fine", "f", 0)),
    ("Full Beard", ("Barbe pleine", "f", 0)), ("Goatee Beard", ("Bouc", "m", 0)), ("Beard", ("Barbe", "f", 0)),
    ("Mustache", ("Moustache", "f", 0)), ("Stubble", ("Barbe de trois jours", "f", 0)),
    ("Henley T-Shirt", ("T-shirt tunisien", "m", 0)), ("Polo T-Shirt", ("Polo", "m", 0)), ("T-Shirt", ("T-shirt", "m", 0)),
    ("Tank Top", ("Débardeur", "m", 0)), ("Sweatshirt", ("Sweat", "m", 0)), ("Shirt", ("Chemise", "f", 0)),
    ("Blazer Jacket", ("Blazer", "m", 0)), ("Bomber Jacket", ("Bomber", "m", 0)), ("Cardigan Jacket", ("Cardigan", "m", 0)),
    ("Biker Jacket", ("Blouson de motard", "m", 0)), ("Suit Jacket", ("Veste de costume", "f", 0)), ("Jacket", ("Veste", "f", 0)),
    ("Hoodie", ("Sweat à capuche", "m", 0)), ("Vest", ("Gilet", "m", 0)), ("Shorts", ("Short", "m", 0)),
    ("Denim Pants", ("Jean", "m", 0)), ("Pants", ("Pantalon", "m", 0)), ("Pencil Skirt", ("Jupe crayon", "f", 0)), ("Skirt", ("Jupe", "f", 0)),
    ("Boots", ("Bottes", "f", 1)), ("Sneakers Shoes", ("Baskets", "f", 1)), ("Oxford Shoes", ("Richelieus", "m", 1)),
    ("Shoes", ("Chaussures", "f", 1)), ("Beanie Hat", ("Bonnet", "m", 0)), ("Bucket Hat", ("Bob", "m", 0)),
    ("Cap Hat", ("Casquette", "f", 0)), ("Cowboy Hat", ("Chapeau de cow-boy", "m", 0)), ("Fedora Hat", ("Fédora", "m", 0)),
    ("Visor Hat", ("Visière", "f", 0)), ("Hat", ("Chapeau", "m", 0)), ("Mask", ("Masque", "m", 0)),
    ("Gloves", ("Gants", "m", 1)), ("Watch", ("Montre", "f", 0)), ("Backpack", ("Sac à dos", "m", 0)),
    ("Duffel Bag", ("Sac de sport", "m", 0)), ("Bikini Bra", ("Haut de bikini", "m", 0)), ("Bra", ("Soutien-gorge", "m", 0)),
    ("Boxers Underwear", ("Caleçon", "m", 0)), ("Briefs Underwear", ("Slip", "m", 0)), ("Swimwear Underwear", ("Bas de maillot", "m", 0)),
    ("Thong Underwear", ("String", "m", 0)), ("Underwear", ("Sous-vêtement", "m", 0)), ("Cocktail Dress", ("Robe de cocktail", "f", 0)),
    ("Mini Dress", ("Robe courte", "f", 0)), ("Wrap Dress", ("Robe portefeuille", "f", 0)), ("Dress", ("Robe", "f", 0)), ("Shades", ("Lunettes", "f", 1)),
]
# The words before it: as they are, or (masculine, feminine).
WORD = {
    "Afro": "afro", "Bob": "au carré", "Bun": "à chignon", "Buzzcut": "rasée", "Cornrows": "à nattes collées",
    "Dreadlocks": "à dreadlocks", "Long": "longue", "Medium": "mi-longue", "Short": "courte", "Mullet": "mulet",
    "Pigtails": "à couettes", "Ponytail": "à queue-de-cheval", "Top": None, "Knot": "à chignon haut", "Mohawk": "à crête",
    "Pixie": "pixie", "Pompadour": "banane", "Quiff": "à houppe", "Spiky": "en épis", "Chevron": "en chevron",
    "Casual": "décontracté", "Dress": "habillé", "Satin": "en satin", "Silk": "en soie", "Velvet": "en velours",
    "Lace": "en dentelle", "Linen": "en lin", "Leather": "en cuir", "Suede": "en daim", "Denim": "en jean",
    "Tactical": "tactique", "Work": "de travail", "Uniform": "d'uniforme", "Track": "de survêtement", "Cargo": "cargo",
    "Swim": "de bain", "Crop": "court", "Cropped": "court", "Patterned": "à motifs", "Striped": "à rayures",
    "Graphic": "imprimé", "Branded": "à logo", "Crewneck": "à col rond", "V-Neck": "à col en V", "Raglan": "raglan",
    "Pullover": None, "Zip": "zippé", "Biker": "de motard", "Cowboy": "de cow-boy", "Tube": "tube", "Mini": "courte",
    "Full": "intégral", "Round": "rondes", "Square": "carrées", "Sports": "de sport", "Wrap": "enveloppantes",
    "Shield": "écran", "Brunette": "brune", "Blonde": "blonde", "Fair": "claire", "Redhead": "rousse",
    "Bleached": "décolorée", "Dyed": "teinte",
}
AGREES = {"décontracté", "habillé", "court", "imprimé", "zippé", "intégral"}
COLOUR = {
    "Black": ("noir", "noire"), "White": ("blanc", "blanche"), "Blue": ("bleu", "bleue"), "Grey": ("gris", "grise"),
    "Green": ("vert", "verte"), "Pink": ("rose", "rose"), "Purple": ("violet", "violette"), "Yellow": ("jaune", "jaune"),
    "Red": ("rouge", "rouge"), "Beige": ("beige", "beige"), "Brown": "marron", "Khaki": "kaki", "Navy": "bleu marine",
    "Olive": "olive", "Orange": "orange", "Cream": "crème", "Gold": "doré", "Silver": "argenté",
}


def agree(word, kind, plural):
    if kind == "f" and not word.endswith("e"):
        word += "e"
    return word + "s" if plural and not word.endswith("s") else word


def french(name):
    name = re.sub(r"\s*#\d+$", "", name)
    words = name.split()
    colours = [w for w in words if w in COLOUR]
    rest = " ".join(w for w in words if w not in COLOUR)
    noun, garment = next((g, f) for g, f in GARMENT if rest == g or rest.endswith(" " + g))
    said, kind, plural = garment
    out = [said]
    for w in rest[: -len(noun)].split():
        w = WORD[w]
        if w:
            out.append(agree(w, kind, plural) if w in AGREES else w)
    for c in colours:
        c = COLOUR[c]
        if isinstance(c, tuple):
            c = c[kind == "f"]
            c = c + "s" if plural and not c.endswith("s") else c
        out.append(c)
    return " ".join(out)


# The first word of a model's name that is one of these says what kind of people it is.
KIND = [
    ("Gang", "criminal"), ("Marginal", "junkie tweaker vagrant homeless unstable shabby"),
    ("Soirée", "nightlife club raver partyred nightclub promoter"), ("Plage", "swim beach watersports surf scuba"),
    ("Motard", "motorcycle"),
    ("Sport", "activewear fitness sport golfer cyclist yoga motocross mountainbiker basketball raceway"),
    ("Luxe", "bigshot sugar plasticsurgery wealthy yacht countryclub elegant corporate artbuyer mansion"),
    ("Campagne", "rural redneck trailer gladesmen swamp mudpark fishing hunter hiker ranch camper country shootinglodge townersstreet"),
    ("Urbain", "hiphop streetwear skate hypebeast streetart phony urban"), ("Artiste", "altfashion hipster bohemian newager hippie eccentric"),
    ("Touriste", "tourist snowbird"), ("Retraité", "retiree"), ("Quotidien", "genpop"), ("Ville", ""),
]
AGE = {"m": ("mûr", "mûre"), "o": ("âgé", "âgée"), "y": ("jeune", "jeune")}
LEADS = [("6b13b6b43f959856", "F", "Lucia"), ("fbf1dae41545b75d", "M", "Jason")]


def people(path):
    out = []
    for line in open(path, encoding="utf-8"):
        part = line.strip().split("|")
        if line.startswith("#") or len(part) != 3 or part[0] not in ("Men", "Women"):
            continue
        name = part[1]
        if "nud" in name:
            continue
        sex, age = name.split("_")[1:3]
        order, label = next((i, k) for i, (k, words) in enumerate(KIND) if any(w in name for w in words.split()) or not words)
        if age in AGE:
            label += ", " + AGE[age][sex == "f"]
        out.append((order, label, part[2], sex.upper()))
    out.sort(key=lambda p: (p[0], p[1]))
    return [(m, s, l) for _, l, m, s in out]


TATTOO = 16
TATTOOS_CATEGORY = "38"
STYLE = {"": "", "Shaded": ", ombré", "Outline": ", contour", "Colored": ", en couleur"}


def tattoos(path):
    """Kerosene's catalogue names items by their place in one list of strings. A tattoo's own name
    stays as the game has it; those it has no name for (made for the story) are left out."""
    lines = open(path, encoding="utf-8").read().split("\n")
    names = []
    for line in lines[next(i for i, l in enumerate(lines) if "kStr[]" in l) + 1:]:
        if line.startswith("}"):
            break
        names.append(json.loads(line.strip().rstrip(",")))
    out = []
    for line in lines:
        m = re.match(r"\s*\{0x([0-9A-F]{8})u, (\d+), (\d+), (\d+), (\d), \d+, \d+\}", line)
        if m and m[2] == TATTOOS_CATEGORY and m[5] in "12":
            name = names[int(m[3])] + STYLE.get(names[int(m[4])], ", " + names[int(m[4])])
            out.append((m[1].lower(), TATTOO, "M" if m[5] == "1" else "F", name))
    return sorted(out, key=lambda r: r[3])


def numbered(rows, key):
    """The same name twice in a list gets a number."""
    total = collections.Counter(key(r) for r in rows)
    seen = collections.Counter()
    for r in rows:
        k = key(r)
        seen[k] += 1
        yield (*r[:-1], f"{r[-1]} {seen[k]}" if total[k] > 1 else r[-1])


def main():
    items = []
    for line in open(sys.argv[1], encoding="utf-8"):
        if line.startswith("#") or not line.strip():
            continue
        item, name, _, category, sex = line.rstrip("\n").split("\t")
        items.append((item, SLOT[category], sex, french(name)))
    items += tattoos(sys.argv[3])
    items.sort(key=lambda r: r[1])
    items = numbered(items, lambda r: (r[1], r[2], r[3]))
    with open(OUT / "wardrobe.tsv", "w", encoding="utf-8", newline="\n") as f:
        f.writelines(f"{i}\t{s}\t{g}\t{n}\n" for i, s, g, n in items)
    rows = LEADS + list(numbered(people(sys.argv[2]), lambda r: (r[1], r[2])))
    with open(OUT / "people.tsv", "w", encoding="utf-8", newline="\n") as f:
        f.writelines("\t".join(r) + "\n" for r in rows)


main()
