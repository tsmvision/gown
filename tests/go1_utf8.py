"""Independent byte-count reference for the go1.27.5 UTF-8 decoder."""


def boundary_count(data):
    # Each malformed byte is preserved as a distinct single-code-point escape.
    return 1 + len(data.decode("utf-8", errors="surrogateescape"))
