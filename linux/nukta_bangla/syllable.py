"""One in-progress syllable, stored in the order the keys were pressed (Bijoy/visual order).

``rendered`` turns it into correct Unicode (logical) order. A port of
``Sources/NuktaEngine/Syllable.swift``; tokens are ``(kind, value)`` tuples:
``consonant``, ``hasanta``, ``explicitHasanta``, ``phala``, ``preKar``, ``postKar``, ``reph``,
``sign``, ``vowel`` and ``waitingKar`` (ি ে ৈ pressed once after a consonant; not shown until the
next key decides).
"""

HASANTA = "্"
ZWNJ = "‌"
ZWJ = "‍"

PRE_BASE_KARS = frozenset(("ি", "ে", "ৈ"))  # ি ে ৈ

# `g` + kar → full vowel.
INDEPENDENT_VOWELS = {
    "া": "আ", "ি": "ই", "ী": "ঈ", "ু": "উ", "ূ": "ঊ",
    "ৃ": "ঋ", "ে": "এ", "ৈ": "ঐ", "ো": "ও", "ৗ": "ঔ",
}


class Syllable:
    __slots__ = ("tokens",)

    def __init__(self, tokens=None):
        self.tokens = list(tokens) if tokens else []

    # MARK: state

    @property
    def is_empty(self):
        return not self.tokens

    @property
    def has_cluster(self):
        return any(t[0] == "consonant" for t in self.tokens)

    @property
    def has_reph(self):
        return any(t[0] == "reph" for t in self.tokens)

    @property
    def has_pre_kar(self):
        return any(t[0] == "preKar" for t in self.tokens)

    @property
    def last_is_hasanta(self):
        return bool(self.tokens) and self.tokens[-1][0] == "hasanta"

    @property
    def waiting_kar(self):
        """The kar of a trailing single-press ি ে ৈ, or None."""
        if self.tokens and self.tokens[-1][0] == "waitingKar":
            return self.tokens[-1][1]
        return None

    @property
    def is_cluster_closed(self):
        """A kar or sign after the consonants closes the cluster: no more consonants can join.
        (A pre-base kar typed first, classic style, doesn't.)"""
        for index, token in enumerate(self.tokens):
            if token[0] in ("postKar", "sign", "explicitHasanta"):
                return True
            if token[0] == "preKar" and index > 0:
                return True
        return False

    @property
    def accepts_phala(self):
        """A phala can still join the consonant: after a kar too (ট + ু + ্য = ট্যু, typed either
        way), but not after ং ঃ ঁ or a visible hasanta, which end the syllable."""
        return self.has_cluster and not any(t[0] in ("sign", "explicitHasanta") for t in self.tokens)

    def append(self, token):
        self.tokens.append(token)

    def remove_last(self):
        self.tokens.pop()

    # MARK: rendering

    @property
    def visible_rendered(self):
        """Nothing goes on screen until there is a consonant to hang it on, except অ and a lone ্.
        A trailing ্ after a consonant shows at once (``m g`` → ম্), so it is clear the next
        consonant joins it."""
        if not self.has_cluster:
            # অ (Shift+F) shows straight away; an f after it still turns it into আ.
            if self.tokens and self.tokens[0][0] == "vowel":
                return self.rendered
            # A lone ্ (g first, on the way to g f → আ) shows on a no-break space (only shown,
            # never typed): a key that changes nothing on screen is one some applications type
            # themselves (users got "gআমার" for g f m v).
            if self.tokens and self.tokens[0][0] == "hasanta":
                return "\N{NO-BREAK SPACE}" + self.rendered
            return ""
        if self.last_is_hasanta and self.has_pre_kar:
            # A ি ে ৈ typed ahead (c j g, on the way to ক্তে) can't sit after the ্: ক্ে would
            # show broken, with a dotted circle. Until the next consonant it stays apart, on a
            # no-break space (only shown, never typed), ahead of the ক্: in the order typed.
            kars = "".join(t[1] for t in self.tokens if t[0] == "preKar")
            rest = Syllable(t for t in self.tokens if t[0] != "preKar")
            return "\N{NO-BREAK SPACE}" + kars + rest.rendered
        if self.waiting_kar is not None:
            return Syllable(self.tokens[:-1]).rendered
        return self.rendered

    @property
    def rendered(self):
        cluster = ""
        pre = ""
        post = []
        signs = ""
        reph = False

        for kind, *rest in self.tokens:
            if kind == "consonant":
                cluster += rest[0]
            elif kind == "hasanta":
                cluster += HASANTA
            elif kind == "explicitHasanta":
                cluster += HASANTA + ZWNJ
            elif kind == "phala":
                # র + ্য needs a ZWJ so it renders as র‍্য (র‍্যাব), not as reph + য.
                if rest[0] == HASANTA + "য" and cluster.endswith("র"):
                    cluster += ZWJ
                cluster += rest[0]
            elif kind == "preKar":
                pre += rest[0]
            elif kind == "postKar":
                post.append(rest[0])
            elif kind == "reph":
                reph = True
            elif kind == "sign":
                signs += rest[0]
            elif kind == "vowel":
                cluster += rest[0]
            elif kind == "waitingKar":
                pass

        # Split vowels: ে … া → ো, ে … ৗ → ৌ, ে … ো → ো; ৗ on its own after a consonant → ৌ (j X → কৌ)
        if pre == "ে" and post:
            if post[0] in ("া", "ো"):
                pre = "ো"
                post.pop(0)
            elif post[0] == "ৗ":
                pre = "ৌ"
                post.pop(0)
        elif not pre and cluster and post and post[0] == "ৗ":
            post[0] = "ৌ"

        # A ্ left at the end of the cluster, with a kar or ং ঃ ঁ after it (c j g Q, j g A f):
        # nothing can follow ্ there, so it was pressed by mistake and is left out (কেং, র্কা),
        # rather than typing ক্েং with a dotted circle. A ্ that ends the syllable (ক্) stays.
        if cluster.endswith(HASANTA) and (pre or post or signs):
            cluster = cluster[:-len(HASANTA)]

        return (("র" + HASANTA) if reph else "") + cluster + pre + "".join(post) + signs
