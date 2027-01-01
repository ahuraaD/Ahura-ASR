// Static WaitOnAddress / WakeByAddressSingle / WakeByAddressAll.
// Some Windows installs lack synchronization.dll and a kernel32 export for
// these, so TelASR carries its own implementation (SRWLOCK + CONDITION_VARIABLE).
#include <windows.h>
#include <string.h>

typedef struct Waiter {
    const void *addr;
    int woken;
    struct Waiter *next;
} Waiter;

#define NBUCKETS 64
static SRWLOCK bucket_locks[NBUCKETS] = { SRWLOCK_INIT };
static CONDITION_VARIABLE bucket_conds[NBUCKETS] = { CONDITION_VARIABLE_INIT };
static Waiter *bucket_heads[NBUCKETS];

static unsigned bucket_of(const void *addr) {
    return (unsigned)(((UINT_PTR)addr >> 3) & (NBUCKETS - 1));
}

BOOL WINAPI WaitOnAddress(volatile VOID *address, PVOID compare_address,
                          SIZE_T address_size, DWORD timeout_ms) {
    unsigned b = bucket_of((const void *)address);
    SRWLOCK *lock = &bucket_locks[b];
    ULONGLONG deadline = (timeout_ms == INFINITE)
        ? ~(ULONGLONG)0 : GetTickCount64() + timeout_ms;
    Waiter me;
    me.addr = (const void *)address;
    me.woken = 0;
    me.next = NULL;

    AcquireSRWLockExclusive(lock);
    if (memcmp((const void *)address, compare_address, address_size) != 0) {
        ReleaseSRWLockExclusive(lock);
        return TRUE;
    }
    me.next = bucket_heads[b];
    bucket_heads[b] = &me;
    BOOL result = FALSE;
    for (;;) {
        if (me.woken) { result = TRUE; break; }
        if (memcmp((const void *)address, compare_address, address_size) != 0) {
            result = TRUE; break;
        }
        DWORD wait_ms;
        if (timeout_ms == INFINITE) {
            wait_ms = INFINITE;
        } else {
            ULONGLONG now = GetTickCount64();
            if (now >= deadline) { result = FALSE; break; }
            wait_ms = (DWORD)(deadline - now);
        }
        if (!SleepConditionVariableSRW(&bucket_conds[b], lock, wait_ms, 0)) {
            if (GetLastError() == ERROR_TIMEOUT && !me.woken &&
                memcmp((const void *)address, compare_address, address_size) == 0) {
                result = FALSE; break;
            }
        }
    }
    // unlink
    Waiter **pp = &bucket_heads[b];
    while (*pp && *pp != &me) pp = &(*pp)->next;
    if (*pp) *pp = me.next;
    ReleaseSRWLockExclusive(lock);
    if (!result) SetLastError(ERROR_TIMEOUT);
    return result;
}

static void wake(const void *address, int all) {
    unsigned b = bucket_of(address);
    AcquireSRWLockExclusive(&bucket_locks[b]);
    int any = 0;
    for (Waiter *w = bucket_heads[b]; w; w = w->next) {
        if (w->addr == address && !w->woken) {
            w->woken = 1;
            any = 1;
            if (!all) break;
        }
    }
    if (any) WakeAllConditionVariable(&bucket_conds[b]);
    ReleaseSRWLockExclusive(&bucket_locks[b]);
}

VOID WINAPI WakeByAddressSingle(PVOID address) { wake(address, 0); }
VOID WINAPI WakeByAddressAll(PVOID address) { wake(address, 1); }

void *__imp_WaitOnAddress = (void *)WaitOnAddress;
void *__imp_WakeByAddressSingle = (void *)WakeByAddressSingle;
void *__imp_WakeByAddressAll = (void *)WakeByAddressAll;
