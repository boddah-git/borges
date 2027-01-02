/* The C interface of borges.
 *
 * - Use a bus from one thread at a time.
 * - Names are NUL-terminated UTF-8. Payloads are bytes, MessagePack by
 *   convention.
 * - Messages and outboxes are only valid inside the callback that got them.
 * - Inside a callback use the outbox: the bus answers BORGES_BUSY.
 * - A callback returns 0, or non-zero if it failed. Never let an exception or
 *   a Go panic cross into the library.
 * - A callback is a function, your pointer and `release` (may be NULL), which
 *   is called once, when the listener is dropped or could not be registered.
 * - Output pointers such as `id` may be NULL.
 */
#ifndef BORGES_H
#define BORGES_H

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

enum {
  BORGES_OK = 0,
  BORGES_INVALID_ARGUMENT = 1,
  BORGES_BUSY = 2,
  BORGES_ALREADY_RESOLVED = 3,
  BORGES_DISPATCH_FAILED = 4,
  BORGES_CALLBACK_FAILED = 5,
  BORGES_NOT_FOUND = 6,
  BORGES_PANICKED = 7
};

typedef struct BorgesBus BorgesBus;
typedef struct BorgesOutbox BorgesOutbox;
typedef struct BorgesRefusal BorgesRefusal;

typedef struct BorgesMessage {
  uint64_t id;
  uint64_t cause; /* meaningful only if has_cause */
  bool has_cause;
  uint64_t root;
  uint32_t depth;
  uint64_t time;
  const char *name; /* such as "Damaged" or "Rejected<CastSpell>" */
  const uint8_t *data;
  size_t len;
  const char *reason; /* why a request was refused, or NULL */
} BorgesMessage;

typedef struct BorgesReactor {
  int32_t (*call)(const BorgesMessage *message, BorgesOutbox *outbox,
                  const void *user);
  const void *user;
  void (*release)(const void *user);
} BorgesReactor;

typedef struct BorgesValidator {
  int32_t (*call)(const BorgesMessage *message, BorgesRefusal *refusal,
                  const void *user);
  const void *user;
  void (*release)(const void *user);
} BorgesValidator;

BorgesBus *borges_bus_new(void);
BorgesBus *borges_bus_new_with_limits(uint32_t max_depth, uint32_t max_records);
int32_t borges_bus_free(BorgesBus *bus);
const char *borges_last_error(const BorgesBus *bus);

int32_t borges_react(const BorgesBus *bus, const char *name, int32_t priority,
                     BorgesReactor callback, uint64_t *id);
int32_t borges_validate(const BorgesBus *bus, const char *name,
                        int32_t priority, BorgesValidator callback,
                        uint64_t *id);
void borges_refuse(BorgesRefusal *refusal, const char *reason);
int32_t borges_resolve(const BorgesBus *bus, const char *name,
                       BorgesReactor callback);
int32_t borges_remove(const BorgesBus *bus, uint64_t id);

int32_t borges_emit(const BorgesBus *bus, const char *name,
                    const uint8_t *data, size_t len, uint64_t *id);
int32_t borges_request(const BorgesBus *bus, const char *name,
                       const uint8_t *data, size_t len, uint64_t *id);
int32_t borges_schedule(const BorgesBus *bus, uint64_t at, const char *name,
                        const uint8_t *data, size_t len, uint64_t *timer);
int32_t borges_cancel(const BorgesBus *bus, uint64_t timer);
int32_t borges_now(const BorgesBus *bus, uint64_t *time);

int32_t borges_outbox_emit(BorgesOutbox *outbox, const char *name,
                           const uint8_t *data, size_t len, uint64_t *id);
int32_t borges_outbox_request(BorgesOutbox *outbox, const char *name,
                              const uint8_t *data, size_t len, uint64_t *id);
int32_t borges_outbox_schedule(BorgesOutbox *outbox, uint64_t at,
                               const char *name, const uint8_t *data,
                               size_t len, uint64_t *timer);
int32_t borges_outbox_cancel(BorgesOutbox *outbox, uint64_t timer);

int32_t borges_dispatch(const BorgesBus *bus);
int32_t borges_advance_to(const BorgesBus *bus, uint64_t time);

#ifdef __cplusplus
}
#endif
#endif
