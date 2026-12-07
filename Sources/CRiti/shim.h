// riti's C API (riti-bridge/riti/include/riti.h) plus the bridge's own functions.
// Link riti-bridge/lib/libnukta_riti.a: run scripts/build_riti.sh first.
#include "../../riti-bridge/riti/include/riti.h"

/// The riti keycode for a character typed on a US layout, or 0 if riti doesn't use it.
uint16_t nukta_riti_keycode(uint32_t ch);

// The user's shortcuts (riti-bridge/src/shortcuts.rs). Strings are UTF-8; a returned string is
// the caller's, freed with nukta_string_free.
typedef struct NuktaShortcuts NuktaShortcuts;
NuktaShortcuts *nukta_shortcuts_new(const char *directory);
void nukta_shortcuts_free(NuktaShortcuts *shortcuts);
/// The text for what was typed if it is a whole code, else NULL.
char *nukta_shortcuts_text(NuktaShortcuts *shortcuts, const char *typed);
/// Every shortcut as a JSON object, code → text.
char *nukta_shortcuts_json(NuktaShortcuts *shortcuts);
/// 0 when saved; 1 bad code, 2 empty text, 3 text too long, 4 not saved.
int32_t nukta_shortcuts_set(NuktaShortcuts *shortcuts, const char *code, const char *text);
bool nukta_shortcuts_remove(NuktaShortcuts *shortcuts, const char *code);
/// A dictionary word the code also spells, else NULL.
char *nukta_dictionary_word(const char *code);
void nukta_string_free(char *text);

// The pick memory (riti-bridge/src/picks.rs).
typedef struct NuktaPicks NuktaPicks;
NuktaPicks *nukta_picks_new(const char *directory);
void nukta_picks_free(NuktaPicks *picks);
/// `previous`: the word typed just before (only a space between), or NULL.
char *nukta_picks_pick(NuktaPicks *picks, const char *typed, const char *previous);
void nukta_picks_remember(NuktaPicks *picks, const char *picked, const char *typed, const char *previous);
void nukta_picks_forget(NuktaPicks *picks, const char *typed, const char *previous);

// What the keyboard learns, and control over it (riti-bridge/src/learning.rs).
typedef struct NuktaLearning NuktaLearning;
NuktaLearning *nukta_learning_new(const char *directory);
void nukta_learning_free(NuktaLearning *learning);
/// `previous` may be NULL.
void nukta_learning_committed(NuktaLearning *learning, const char *typed, const char *word, bool literal,
                              const char *previous);
/// A JSON array of strings.
char *nukta_learning_completions(NuktaLearning *learning, const char *typed);
bool nukta_learning_is_learned(NuktaLearning *learning, const char *word);
bool nukta_learning_forget(NuktaLearning *learning, const char *word);
/// A JSON array of {"word", "roman", "count", "learned"}.
char *nukta_learning_words(NuktaLearning *learning);
/// JSON: {"learned", "learning", "pairs", "picks", "shortcuts"}.
char *nukta_data_summary(const char *directory);
bool nukta_data_clear(const char *directory);
char *nukta_data_export(const char *directory);
/// NULL if `text` isn't an export; else JSON {"words", "pairs", "picks", "shortcuts",
/// "conflicts": [{"code", "here", "file"}]}.
char *nukta_data_import(const char *directory, const char *text);

/// Typos (riti-bridge/src/typos.rs): JSON array of the dictionary words one slip of the fingers away
/// from `typed` (`bnagla` → বাংলা), the likeliest first; empty when it spells a word already.
char *nukta_typo_corrections(const char *typed);
