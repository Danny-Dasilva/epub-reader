/* Compare installed eSpeak IPA modes with fixed text; no book data or audio. */
#include <dlfcn.h>
#include <stdio.h>
#include <stdlib.h>

int main(int argc, char **argv) {
    if (argc != 4) {
        fprintf(stderr, "usage: espeak-modes LIBRARY DATA_PARENT TEXT\n");
        return 2;
    }
    void *library = dlopen(argv[1], RTLD_NOW | RTLD_LOCAL);
    if (!library) { fprintf(stderr, "dlopen: %s\n", dlerror()); return 1; }
    int (*initialize)(int, int, const char *, int) = dlsym(library, "espeak_Initialize");
    int (*set_voice)(const char *) = dlsym(library, "espeak_SetVoiceByName");
    const char *(*convert)(const void **, int, int) = dlsym(library, "espeak_TextToPhonemes");
    if (!initialize || !set_voice || !convert) { fprintf(stderr, "missing symbol\n"); return 1; }
    if (initialize(2, 0, argv[2], 0x8000) <= 0 || set_voice("en-us") != 0) {
        fprintf(stderr, "eSpeak initialization failed\n"); return 1;
    }
    const int modes[] = {2, 0x82, 0x82 | ('^' << 8)};
    for (size_t i = 0; i < sizeof(modes) / sizeof(modes[0]); i++) {
        const void *cursor = argv[3];
        printf("mode=%d text=", modes[i]);
        while (cursor) {
            const void *before = cursor;
            const char *out = convert(&cursor, 1, modes[i]);
            if (!out) break;
            fputs(out, stdout);
            if (cursor == before) { fprintf(stderr, "cursor did not advance\n"); return 1; }
        }
        putchar('\n');
    }
    dlclose(library);
    return 0;
}
