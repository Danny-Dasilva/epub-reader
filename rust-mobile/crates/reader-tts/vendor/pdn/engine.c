// A small, trap-safe interface to the mesm-tts engine (pdn.c).
//
// pdn.c is `wasm2c` output for web/v3/engine/pdn.wasm of mesmertech/mesm-tts,
// which is published only as WebAssembly. A fault inside it unwinds to the
// functions here and is reported as an error instead of ending the process.
#include <stdint.h>
#include <stdlib.h>
#include <string.h>

#include "pdn.h"
#include "wasm-rt-impl.h"

struct mesm_engine {
  w2c_pdn module;
  uint32_t ids;
  uint32_t capacity;
};

// Continue here with a nonzero value if the engine traps.
#define TRY() (WASM_RT_SAVE_STACK_DEPTH(), WASM_RT_SETJMP(g_wasm_rt_jmp_buf))

// Where this exact build keeps the pointer to its map from frame to phoneme.
#define FRAME_MAP 1071772u

static uint32_t put(w2c_pdn* m, const void* data, uint32_t size) {
  uint32_t at = w2c_pdn_pdn_alloc(m, size);
  if ((uint64_t)at + size > m->w2c_memory.size) wasm_rt_trap(WASM_RT_TRAP_OOB);
  memcpy(m->w2c_memory.data + at, data, size);
  return at;
}

void mesm_engine_free(struct mesm_engine* e) {
  if (!e) return;
  wasm2c_pdn_free(&e->module);
  free(e);
}

struct mesm_engine* mesm_engine_new(const uint8_t* weights, uint32_t weights_size, const uint8_t* tensors, uint32_t tensor_count,
                                    const int32_t* ints, uint32_t int_count, const float* floats, uint32_t float_count, uint32_t capacity) {
  struct mesm_engine* e = calloc(1, sizeof *e);
  if (!e) return NULL;
  wasm_rt_init();
  if (TRY() != 0) {
    mesm_engine_free(e);
    return NULL;
  }
  w2c_pdn* m = &e->module;
  wasm2c_pdn_instantiate(m);
  uint32_t blob = put(m, weights, weights_size);
  uint32_t desc = put(m, tensors, 64 * tensor_count);
  uint32_t ic = put(m, ints, 4 * int_count);
  uint32_t fc = put(m, floats, 4 * float_count);
  e->ids = w2c_pdn_pdn_alloc(m, 4 * capacity);
  e->capacity = capacity;
  // Integer matrix products everywhere, as the published loader asks for.
  if (w2c_pdn_pdn_init_opt(m, blob, desc, tensor_count, ic, fc, 2, 0x7f)) {
    mesm_engine_free(e);
    return NULL;
  }
  return e;
}

// Speak one run of phoneme ids. Returns the number of samples, or 0 on failure.
// `wave` and `map` stay valid until the next call.
uint32_t mesm_engine_speak(struct mesm_engine* e, const int32_t* ids, uint32_t count, float speed, int32_t seed,
                           const float** wave, const int32_t** map, uint32_t* frames) {
  if (count > e->capacity) return 0;
  if (TRY() != 0) return 0;
  w2c_pdn* m = &e->module;
  memcpy(m->w2c_memory.data + e->ids, ids, 4 * (size_t)count);
  w2c_pdn_pdn_noise_mode(m, 0, seed);
  uint32_t total = w2c_pdn_pdn_text(m, e->ids, count, speed);
  uint32_t samples = w2c_pdn_pdn_decode(m);
  uint32_t at = w2c_pdn_pdn_wave(m), map_at;
  uint64_t size = m->w2c_memory.size;
  memcpy(&map_at, m->w2c_memory.data + FRAME_MAP, 4);
  if (at + 4 * (uint64_t)samples > size) return 0;
  *wave = (const float*)(m->w2c_memory.data + at);
  *map = map_at + 4 * (uint64_t)total <= size && map_at % 4 == 0 ? (const int32_t*)(m->w2c_memory.data + map_at) : NULL;
  *frames = total;
  return samples;
}
