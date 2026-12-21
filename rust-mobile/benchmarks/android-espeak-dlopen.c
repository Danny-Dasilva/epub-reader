/* Standalone eSpeak load/phonemization smoke test. No user book data is read. */
#include <dlfcn.h>
#include <stdio.h>
#include <string.h>

int main(int argc, char **argv) {
    if (argc != 3) {
        fprintf(stderr, "usage: android-espeak-dlopen LIBRARY DATA_PARENT\n");
        return 2;
    }
    void *library = dlopen(argv[1], RTLD_NOW | RTLD_LOCAL);
    if (!library) { fprintf(stderr, "dlopen: %s\n", dlerror()); return 1; }
    int (*initialize)(int, int, const char *, int) = dlsym(library, "espeak_Initialize");
    int (*set_voice)(const char *) = dlsym(library, "espeak_SetVoiceByName");
    const char *(*convert)(const void **, int, int) = dlsym(library, "espeak_TextToPhonemes");
    if (!initialize || !set_voice || !convert) { fprintf(stderr, "missing eSpeak symbol\n"); return 1; }
    int rate = initialize(2, 0, argv[2], 0x8000);
    if (rate <= 0 || set_voice("en-us") != 0) { fprintf(stderr, "eSpeak initialization failed\n"); return 1; }
    const char *input = "Hello world.";
    const void *cursor = input;
    const char *phonemes = convert(&cursor, 1, 0x82 | ('^' << 8));
    if (!phonemes || !*phonemes || cursor == (const void *)input) {
        fprintf(stderr, "phonemization returned no output or progress\n");
        return 1;
    }
    printf("rate=%d phonemes=%s\n", rate, phonemes);
    dlclose(library);
    return 0;
}
