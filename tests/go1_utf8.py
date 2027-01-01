"""Independent byte-count reference for the go1.0.1 UTF-8 decoder."""
import re

# Match shortest-form sequences up to 21 bits. This includes encoded
# surrogates. Any other byte begins a one-byte decoding step.
_UNIT = re.compile(
    rb"[\xc2-\xdf][\x80-\xbf]"
    rb"|(?:\xe0[\xa0-\xbf]|[\xe1-\xef][\x80-\xbf])[\x80-\xbf]"
    rb"|(?:\xf0[\x90-\xbf]|[\xf1-\xf7][\x80-\xbf])[\x80-\xbf]{2}"
    rb"|[\x00-\xff]"
)


def boundary_count(data):
    return 1 + sum(1 for _ in _UNIT.finditer(data))
