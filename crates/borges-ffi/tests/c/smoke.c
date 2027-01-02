/* Uses the library as another language would. From the repository root:
 *
 *   cargo build -p borges-ffi
 *   cc -Wall -Werror -Icrates/borges-ffi/include crates/borges-ffi/tests/c/smoke.c \
 *      -Ltarget/debug -lborges_ffi -o target/smoke
 *   LD_LIBRARY_PATH=target/debug target/smoke
 */
#include <assert.h>
#include <stdio.h>
#include <string.h>

#include "borges.h"

typedef struct {
  const BorgesBus *bus;
  int jumped, refused, released;
} Game;

static int32_t low_enough(const BorgesMessage *m, BorgesRefusal *no, const void *user) {
  (void)user;
  if (m->data[0] >= 5) borges_refuse(no, "too high");
  return 0;
}

static int32_t jump(const BorgesMessage *m, BorgesOutbox *out, const void *user) {
  Game *game = (Game *)user;
  game->jumped += m->data[0];
  assert(borges_dispatch(game->bus) == BORGES_BUSY);
  return borges_outbox_schedule(out, m->time + 1, "Landed", m->data, m->len, NULL);
}

static int32_t count_refusal(const BorgesMessage *m, BorgesOutbox *out, const void *user) {
  (void)out;
  assert(strcmp(m->name, "Rejected<Jump>") == 0);
  assert(strcmp(m->reason, "too high") == 0);
  ((Game *)user)->refused++;
  return 0;
}

static int32_t broken(const BorgesMessage *m, BorgesOutbox *out, const void *user) {
  (void)user, (void)m, (void)out;
  return 1;
}

static void release(const void *user) { ((Game *)user)->released++; }

#define REACT(fn) ((BorgesReactor){fn, &game, release})

int main(void) {
  BorgesBus *bus = borges_bus_new();
  Game game = {bus, 0, 0, 0};
  const uint8_t low = 2, high = 9;

  assert(borges_validate(bus, "Jump", 0, (BorgesValidator){low_enough, &game, release}, NULL) == BORGES_OK);
  assert(borges_resolve(bus, "Jump", REACT(jump)) == BORGES_OK);
  assert(borges_resolve(bus, "Jump", REACT(jump)) == BORGES_ALREADY_RESOLVED);
  assert(game.released == 1);
  assert(borges_react(bus, "Rejected<Jump>", 0, REACT(count_refusal), NULL) == BORGES_OK);
  uint64_t id;
  assert(borges_react(bus, "Landed", 0, REACT(broken), &id) == BORGES_OK);

  borges_request(bus, "Jump", &low, 1, NULL);
  borges_request(bus, "Jump", &high, 1, NULL);
  assert(borges_dispatch(bus) == BORGES_OK);
  assert(game.jumped == 2 && game.refused == 1);

  assert(borges_advance_to(bus, 1) == BORGES_CALLBACK_FAILED);
  assert(borges_remove(bus, id) == BORGES_OK);

  borges_request(bus, "Nobody", NULL, 0, NULL);
  assert(borges_dispatch(bus) == BORGES_DISPATCH_FAILED);
  printf("%s\n", borges_last_error(bus));

  assert(borges_bus_free(bus) == BORGES_OK);
  assert(game.released == 5);
  puts("ok");
  return 0;
}
