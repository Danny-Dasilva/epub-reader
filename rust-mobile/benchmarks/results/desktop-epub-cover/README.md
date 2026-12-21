# Desktop EPUB cover smoke check

A synthetic EPUB with a PNG cover was loaded into an isolated library. The desktop reader extracted and cached a JPEG thumbnail, displayed it, opened the book via AT-SPI, and returned to the library. The fixture is constructed by `check.py`; `library.png` and `result.txt` capture the result. This covers one EPUB and one image format, not general EPUB compatibility, very large covers or physical-device behavior.
