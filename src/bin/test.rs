//! AirLibc test runner: compiles real C programs with gcc against AirLibc
//! (no glibc, no musl, -nostdlib), runs them, and checks their output.
//!
//! Usage: cargo run --release --bin airlibc-test [-- filter]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

struct Case {
    name: &'static str,
    source: &'static str,
    expect: &'static [&'static str],
}

const CORE_C: &str = r#"
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <ctype.h>
#include <errno.h>
#include <limits.h>
#include <stdint.h>

static int cmp_int(const void *a, const void *b) {
    int x = *(const int *)a, y = *(const int *)b;
    return (x > y) - (x < y);
}
int main(void) {
    char buf[512];
    int n = snprintf(buf, sizeof buf, "%d|%s|%5.2f|%#x|%lld|%u|%c|%p|%-6s|%06d",
        -42, "hi", 3.14159, 255, 1234567890123LL, 4000000000u, 'Z', (void *)0x1234, "ab", 42);
    printf("fmt=[%s] n=%d\n", buf, n);
    printf("pct=100%% width=[%8s] [%-8s] prec=[%.3s] zebra=[%05d] plus=[%+d]\n",
        "x", "y", "abcdef", -7, 9);
    printf("hex=[%08x] %X oct=[%o] char=[%c]\n", 0xbeef, 0xbeef, 511, 'q');
    printf("float=[%.2f] [%8.3f] [%-8.1f] sci=[%.3e] g=[%g] [%g]\n",
        1.5, 3.14159, 2.5, 12345.678, 0.0001234, 100000.0);

    char s1[64] = "hello";
    strcat(s1, ", world");
    printf("str=%s len=%zu cmp=%d up=%d lower=%c\n", s1, strlen(s1), strcmp("a","b") < 0, isalpha('A') != 0, (char)toupper('m'));
    char *dup = strdup(s1);
    printf("dup=%s rchr=%s strstr=%s\n", dup, strrchr(s1, 'w'), strstr(s1, "wor"));
    free(dup);
    char tok[] = "a,b,,c";
    char *save = NULL;
    for (char *t = strtok_r(tok, ",", &save); t; t = strtok_r(NULL, ",", &save)) printf("tok=%s\n", t);
    char mv[16] = "abcdef";
    memmove(mv + 2, mv, 4);
    mv[6] = 0;
    int mc = memcmp("abc", "abd", 3);
    memset(mv, 'x', 3);
    printf("memmove=%s memcmp_sign=%d memset=%s\n", mv, mc < 0 ? -1 : 1, mv);

    long v = strtol("  -0x1f", NULL, 0);
    unsigned long uv = strtoul("4294967295", NULL, 10);
    double d = strtod("3.5e2", NULL);
    printf("strtol=%ld strtoul=%lu strtod=%.1f atoi=%d\n", v, uv, d, atoi("1234"));

    int arr[8] = {5,3,9,1,7,2,8,4};
    qsort(arr, 8, sizeof(int), cmp_int);
    int key = 7;
    int *found = bsearch(&key, arr, 8, sizeof(int), cmp_int);
    printf("sorted=%d,%d,%d,%d,%d,%d,%d,%d found=%d\n", arr[0],arr[1],arr[2],arr[3],arr[4],arr[5],arr[6],arr[7], found ? *found : -1);

    // allocator stress
    void *ptrs[128];
    int ok = 1;
    for (int i = 0; i < 128; i++) {
        ptrs[i] = malloc((size_t)(i * 37 + 1));
        if (!ptrs[i]) ok = 0;
        memset(ptrs[i], i & 0xff, (size_t)(i * 37 + 1));
    }
    for (int i = 0; i < 128; i++) {
        unsigned char *p = ptrs[i];
        for (int j = 0; j < i * 37 + 1; j++) if (p[j] != (unsigned char)(i & 0xff)) ok = 0;
    }
    for (int i = 0; i < 128; i += 2) free(ptrs[i]);
    for (int i = 1; i < 128; i += 2) ptrs[i] = realloc(ptrs[i], 100000 + i);
    for (int i = 1; i < 128; i += 2) { if (!ptrs[i]) ok = 0; free(ptrs[i]); }
    char *c = calloc(64, 8);
    for (int i = 0; i < 512; i++) if (c[i] != 0) ok = 0;
    free(c);
    printf("alloc=%d\n", ok);

    // errno + file
    FILE *f = fopen("airlibc-tmp-but-removed.txt", "w");
    if (f) fclose(f);
    FILE *missing = fopen("/nonexistent-airlibc-file", "r");
    printf("missing=%d errno=%d strerror=%s\n", missing == NULL, errno == ENOENT, strerror(ENOENT));
    return 0;
}
"#;

const STDIO_C: &str = r#"
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>
int main(int argc, char **argv) {
    const char *path = "airlibc-stdio-test.tmp";
    FILE *f = fopen(path, "w+");
    if (!f) { printf("FAIL open\n"); return 1; }
    fprintf(f, "line1\nline2\n");
    fputs("line3\n", f);
    fputc('X', f);
    fflush(f);
    printf("tell=%ld\n", (long)ftell(f));
    rewind(f);
    char buf[64];
    while (fgets(buf, sizeof buf, f)) printf("got=%s", buf);
    printf("\n");
    printf("feof=%d ferror=%d\n", feof(f) != 0, ferror(f) != 0);
    fclose(f);

    FILE *r = fopen(path, "r");
    fseek(r, 6, SEEK_SET);
    int n = (int)fread(buf, 1, 5, r);
    buf[n] = 0;
    printf("seekread=%s n=%d\n", buf, n);
    fclose(r);

    char *line = NULL;
    size_t cap = 0;
    r = fopen(path, "r");
    ssize_t got = getline(&line, &cap, r);
    printf("getline=%zd [%s]", got, line);
    free(line);
    fclose(r);

    FILE *t = tmpfile();
    fprintf(t, "tmpdata");
    rewind(t);
    memset(buf, 0, sizeof buf);
    fread(buf, 1, 7, t);
    printf("tmp=%s\n", buf);
    fclose(t);
    remove(path);

    int p[2];
    if (pipe(p) != 0) return 2;
    if (write(p[1], "pipe!", 5) != 5) return 3;
    memset(buf, 0, sizeof buf);
    read(p[0], buf, 5);
    printf("pipe=%s\n", buf);
    close(p[0]); close(p[1]);

    int a = 0; char word[32] = {0}; double dv = 0;
    sscanf("123 hello 2.5", "%d %31s %lf", &a, word, &dv);
    printf("sscanf=%d %s %.1f argc=%d\n", a, word, dv, argc);
    for (int i = 1; i < argc; i++) printf("arg%d=%s\n", i, argv[i]);
    return 0;
}
"#;

const MATH_C: &str = r#"
#include <stdio.h>
#include <math.h>
static int near(double a, double b, double eps) { double d = a - b; if (d < 0) d = -d; return d <= eps; }
int main(void) {
    int ok = 1;
    ok &= near(sqrt(2.0), 1.4142135623730951, 1e-12);
    ok &= near(sin(1.0), 0.8414709848078965, 1e-12);
    ok &= near(cos(1.0), 0.5403023058681398, 1e-12);
    ok &= near(tan(0.5), 0.5463024898437905, 1e-12);
    ok &= near(atan2(1.0, 1.0), 0.7853981633974483, 1e-12);
    ok &= near(asin(0.5), 0.5235987755982989, 1e-12);
    ok &= near(acos(0.5), 1.0471975511965979, 1e-12);
    ok &= near(exp(1.0), 2.718281828459045, 1e-12);
    ok &= near(log(10.0), 2.302585092994046, 1e-12);
    ok &= near(log2(1024.0), 10.0, 1e-12);
    ok &= near(log10(1000.0), 3.0, 1e-12);
    ok &= near(pow(2.0, 10.0), 1024.0, 1e-9);
    ok &= near(pow(2.0, 0.5), 1.4142135623730951, 1e-12);
    ok &= near(pow(-2.0, 3.0), -8.0, 1e-12);
    ok &= near(fmod(10.5, 3.0), 1.5, 1e-12);
    ok &= near(floor(-2.5), -3.0, 0.0) && near(ceil(2.1), 3.0, 0.0) && near(round(2.5), 3.0, 0.0);
    ok &= near(hypot(3.0, 4.0), 5.0, 1e-12);
    ok &= near(cbrt(27.0), 3.0, 1e-12);
    ok &= near(sinh(1.0), 1.1752011936438014, 1e-11);
    ok &= near(cosh(1.0), 1.5430806348152437, 1e-11);
    ok &= near(tanh(1.0), 0.7615941559557649, 1e-11);
    ok &= near(lgamma(5.0), log(24.0), 1e-10);
    ok &= near(tgamma(5.0), 24.0, 1e-9);
    ok &= near(erf(1.0), 0.8427007929497149, 1e-6);
    int e = 0; double m = frexp(8.0, &e);
    ok &= near(m, 0.5, 1e-12) && e == 4;
    ok &= near(ldexp(0.5, 4), 8.0, 1e-12);
    double ip = 0; double fp = modf(3.25, &ip);
    ok &= near(ip, 3.0, 0.0) && near(fp, 0.25, 1e-12);
    ok &= isnan(sqrt(-1.0)) != 0;
    printf("math=%d sqrt=%.15f sin=%.15f log=%.15f\n", ok, sqrt(2.0), sin(1.0), log(10.0));
    return ok ? 0 : 1;
}
"#;

const TIME_C: &str = r#"
#include <stdio.h>
#include <time.h>
#include <string.h>
#include <locale.h>
#include <dirent.h>
#include <sys/stat.h>
#include <sys/utsname.h>
#include <unistd.h>
int main(void) {
    time_t t = 1700000000;
    struct tm tmv;
    gmtime_r(&t, &tmv);
    char buf[64];
    strftime(buf, sizeof buf, "%Y-%m-%d %H:%M:%S %a %b %j", &tmv);
    time_t back = timegm(&tmv);
    struct tm m = {0};
    m.tm_year = 125; m.tm_mon = 0; m.tm_mday = 1;
    time_t y2025 = timegm(&m);
    printf("gmtime=%s back=%ld y2025=%ld\n", buf, (long)back, (long)y2025);
    time_t now = time(NULL);
    printf("time_ok=%d\n", now > 1700000000 ? 1 : 0);
    printf("locale=%s dp=%s\n", setlocale(LC_ALL, "C"), localeconv()->decimal_point);
    char cwdbuf[256];
    printf("cwd=%s\n", getcwd(cwdbuf, sizeof cwdbuf) ? "yes" : "no");
    struct stat st;
    printf("stat=%d isdir=%d\n", stat("/", &st), S_ISDIR(st.st_mode) != 0);
    DIR *d = opendir("/");
    int entries = 0;
    if (d) { while (readdir(d)) entries++; closedir(d); }
    printf("root_entries=%d\n", entries > 5);
    struct utsname u;
    uname(&u);
    printf("uname=%s %s\n", u.sysname, u.machine);
    char host[128];
    gethostname(host, sizeof host);
    printf("host_ok=%d\n", host[0] != 0 ? 1 : 0);
    return 0;
}
"#;

const PTHREAD_C: &str = r#"
#include <stdio.h>
#include <pthread.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>

static pthread_mutex_t m = PTHREAD_MUTEX_INITIALIZER;
static pthread_mutex_t rec = PTHREAD_MUTEX_INITIALIZER_KIND(PTHREAD_MUTEX_RECURSIVE);
static long counter = 0;
static void *worker(void *arg) {
    long id = (long)arg;
    for (int i = 0; i < 20000; i++) {
        pthread_mutex_lock(&m);
        counter++;
        pthread_mutex_unlock(&m);
    }
    return (void *)(id * 10 + 1);
}
static pthread_cond_t cond = PTHREAD_COND_INITIALIZER;
static int ready = 0;
static void *waiter(void *arg) {
    (void)arg;
    pthread_mutex_lock(&m);
    while (!ready) pthread_cond_wait(&cond, &m);
    pthread_mutex_unlock(&m);
    return (void *)42;
}
static pthread_once_t once = PTHREAD_ONCE_INIT;
static int once_count = 0;
static void do_once(void) { once_count++; }
static pthread_key_t key;
static void *key_worker(void *arg) {
    long id = (long)arg;
    pthread_setspecific(key, (void *)(id + 100));
    usleep(1000);
    return (void *)(long)(intptr_t)pthread_getspecific(key);
}
static pthread_rwlock_t rw = PTHREAD_RWLOCK_INITIALIZER;
static int shared = 0;
static void *rw_reader(void *arg) {
    (void)arg;
    for (int i = 0; i < 1000; i++) {
        pthread_rwlock_rdlock(&rw);
        if (shared < 0) return (void *)1;
        pthread_rwlock_unlock(&rw);
    }
    return (void *)0;
}
static void *rw_writer(void *arg) {
    (void)arg;
    for (int i = 0; i < 1000; i++) {
        pthread_rwlock_wrlock(&rw);
        shared++;
        pthread_rwlock_unlock(&rw);
    }
    return (void *)0;
}
int main(void) {
    pthread_t th[4];
    for (long i = 0; i < 4; i++) pthread_create(&th[i], NULL, worker, (void *)i);
    long rv_sum = 0;
    for (int i = 0; i < 4; i++) { void *rv = NULL; pthread_join(th[i], &rv); rv_sum += (long)rv; }
    printf("counter=%ld rv_sum=%ld\n", counter, rv_sum);

    pthread_t w;
    pthread_create(&w, NULL, waiter, NULL);
    usleep(5000);
    pthread_mutex_lock(&m);
    ready = 1;
    pthread_cond_signal(&cond);
    pthread_mutex_unlock(&m);
    void *wr = NULL; pthread_join(w, &wr);
    printf("cond=%ld\n", (long)wr);

    pthread_mutex_lock(&rec); pthread_mutex_lock(&rec); pthread_mutex_unlock(&rec); pthread_mutex_unlock(&rec);
    printf("recursive=ok\n");

    pthread_t o[8];
    for (int i = 0; i < 8; i++) pthread_create(&o[i], NULL, (void *(*)(void *))do_once_worker, NULL);
    for (int i = 0; i < 8; i++) pthread_join(o[i], NULL);
    printf("once=%d\n", once_count);

    pthread_key_create(&key, NULL);
    pthread_t k[2];
    for (long i = 0; i < 2; i++) pthread_create(&k[i], NULL, key_worker, (void *)i);
    long ks = 0;
    for (int i = 0; i < 2; i++) { void *rv = NULL; pthread_join(k[i], &rv); ks += (long)rv; }
    printf("tls=%ld self=%d\n", ks, pthread_equal(pthread_self(), pthread_self()));

    pthread_t r[3], wr2;
    pthread_create(&wr2, NULL, rw_writer, NULL);
    for (int i = 0; i < 3; i++) pthread_create(&r[i], NULL, rw_reader, NULL);
    pthread_join(wr2, NULL);
    for (int i = 0; i < 3; i++) pthread_join(r[i], NULL);
    printf("rwlock=%d\n", shared);
    return 0;
}
"#;

// The once worker needs to be a named function; inject it before main.
const PTHREAD_C_FIXED: &str = r#"
static void *do_once_worker(void *arg) { (void)arg; pthread_once(&once, do_once); return NULL; }
"#;

const DL_C: &str = r#"
#include <stdio.h>
#include <dlfcn.h>
int main(void) {
    void *h = dlopen("./libairplugin.so", RTLD_NOW);
    if (!h) { printf("dlopen failed: %s\n", dlerror()); return 1; }
    int (*add)(int, int) = (int (*)(int, int))dlsym(h, "air_plugin_add");
    double (*scale)(double, double) = (double (*)(double, double))dlsym(h, "air_plugin_scale");
    void (*hello)(void) = (void (*)(void))dlsym(h, "air_plugin_hello");
    if (!add || !scale || !hello) { printf("dlsym failed: %s\n", dlerror()); return 2; }
    hello();
    printf("add=%d scale=%.2f\n", add(20, 22), scale(2.5, 4.0));
    printf("missing=%p\n", dlsym(h, "no_such_symbol_xyz"));
    dlclose(h);
    return 0;
}
"#;

const DL_PLUGIN_C: &str = r#"
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
int air_plugin_add(int a, int b) { return a + b; }
double air_plugin_scale(double x, double y) { return x * y; }
void air_plugin_hello(void) {
    char *p = malloc(32);
    strcpy(p, "hello from plugin");
    printf("plugin: %s\n", p);
    free(p);
}
__attribute__((constructor)) static void plug_init(void) { printf("plugin: constructor ran\n"); }
"#;

const NET_C: &str = r#"
#include <stdio.h>
#include <string.h>
#include <stdlib.h>
#include <unistd.h>
#include <sys/socket.h>
#include <netinet/in.h>
#include <arpa/inet.h>
#include <netdb.h>
#include <sys/wait.h>
int main(void) {
    int sv[2];
    if (socketpair(AF_UNIX, SOCK_STREAM, 0, sv) != 0) return 1;
    if (send(sv[0], "air", 3, 0) != 3) return 2;
    char b[16] = {0};
    if (recv(sv[1], b, sizeof b, 0) != 3) return 3;
    printf("socketpair=%s\n", b);
    close(sv[0]); close(sv[1]);

    struct in_addr a;
    char ip[64];
    inet_pton(AF_INET, "192.168.1.7", &a);
    inet_ntop(AF_INET, &a, ip, sizeof ip);
    printf("pton=%s aton=%08x ntoa=%s htons=%04x\n", ip, ntohl(a.s_addr), inet_ntoa(a), htons(0x1234));
    struct in6_addr a6;
    inet_pton(AF_INET6, "2001:db8::1", &a6);
    inet_ntop(AF_INET6, &a6, ip, sizeof ip);
    printf("v6=%s\n", ip);

    // TCP connect on loopback to a forked server
    int ls = socket(AF_INET, SOCK_STREAM, 0);
    int one = 1;
    setsockopt(ls, SOL_SOCKET, SO_REUSEADDR, &one, sizeof one);
    struct sockaddr_in sa;
    memset(&sa, 0, sizeof sa);
    sa.sin_family = AF_INET;
    sa.sin_port = htons(0);
    sa.sin_addr.s_addr = htonl(INADDR_LOOPBACK);
    if (bind(ls, (struct sockaddr *)&sa, sizeof sa) != 0) return 4;
    socklen_t sl = sizeof sa;
    getsockname(ls, (struct sockaddr *)&sa, &sl);
    listen(ls, 4);
    pid_t pid = fork();
    if (pid == 0) {
        int c = accept(ls, NULL, NULL);
        char msg[32] = {0};
        int n = (int)recv(c, msg, sizeof msg - 1, 0);
        send(c, "pong", 4, 0);
        _exit(n > 0 && strcmp(msg, "ping") == 0 ? 0 : 1);
    }
    int cs = socket(AF_INET, SOCK_STREAM, 0);
    if (connect(cs, (struct sockaddr *)&sa, sizeof sa) != 0) return 5;
    send(cs, "ping", 4, 0);
    char resp[16] = {0};
    recv(cs, resp, 4, 0);
    int st = 0;
    waitpid(pid, &st, 0);
    printf("tcp=%s child=%d\n", resp, WEXITSTATUS(st));
    close(cs); close(ls);

    struct addrinfo *ai = NULL;
    struct addrinfo hints;
    memset(&hints, 0, sizeof hints);
    hints.ai_family = AF_INET;
    hints.ai_socktype = SOCK_STREAM;
    int r = getaddrinfo("localhost", "8080", &hints, &ai);
    if (r == 0 && ai) {
        struct sockaddr_in *p = (struct sockaddr_in *)ai->ai_addr;
        inet_ntop(AF_INET, &p->sin_addr, ip, sizeof ip);
        printf("localhost=%s port=%d\n", ip, ntohs(p->sin_port));
        freeaddrinfo(ai);
    } else {
        printf("localhost_resolve_failed=%d\n", r);
    }

    // Real DNS query against a local UDP responder started by the test runner
    setenv("AIRLIBC_DNS_SERVER", "127.0.0.1", 1);
    setenv("AIRLIBC_DNS_PORT", "15353", 1);
    ai = NULL;
    r = getaddrinfo("flarium.test", "80", &hints, &ai);
    if (r == 0 && ai) {
        struct sockaddr_in *p = (struct sockaddr_in *)ai->ai_addr;
        inet_ntop(AF_INET, &p->sin_addr, ip, sizeof ip);
        printf("dns=%s port=%d\n", ip, ntohs(p->sin_port));
        freeaddrinfo(ai);
    } else {
        printf("dns_failed=%d\n", r);
    }
    struct hostent *he = gethostbyname("flarium.test");
    if (he && he->h_addr_list[0]) {
        struct in_addr ha;
        memcpy(&ha, he->h_addr_list[0], 4);
        printf("hostbyname=%s\n", inet_ntoa(ha));
    }
    return 0;
}
"#;

const DNS_SERVER_C: &str = r#"
// Minimal UDP DNS responder for flarium.test -> 93.184.216.34 on 127.0.0.1:15353
#include <stdio.h>
#include <string.h>
#include <unistd.h>
#include <stdlib.h>
#include <sys/socket.h>
#include <netinet/in.h>
#include <arpa/inet.h>
int main(void) {
    int fd = socket(AF_INET, SOCK_DGRAM, 0);
    struct sockaddr_in sa;
    memset(&sa, 0, sizeof sa);
    sa.sin_family = AF_INET;
    sa.sin_port = htons(15353);
    sa.sin_addr.s_addr = htonl(INADDR_LOOPBACK);
    if (bind(fd, (struct sockaddr *)&sa, sizeof sa) != 0) { perror("bind"); return 1; }
    for (;;) {
        unsigned char q[512];
        struct sockaddr_in from;
        socklen_t fl = sizeof from;
        ssize_t n = recvfrom(fd, q, sizeof q, 0, (struct sockaddr *)&from, &fl);
        if (n < 12) break;
        unsigned char r[512];
        memcpy(r, q, (size_t)n);
        r[2] = 0x81; r[3] = 0x80;      // response, no error
        r[6] = 0; r[7] = 1;            // ancount = 1
        size_t len = (size_t)n;
        unsigned char ans[] = {0xc0,0x0c, 0,1, 0,1, 0,0,0,60, 0,4, 93,184,216,34};
        memcpy(r + len, ans, sizeof ans);
        len += sizeof ans;
        sendto(fd, r, len, 0, (struct sockaddr *)&from, fl);
    }
    close(fd);
    return 0;
}
"#;

const CJ_LIB_TEST_C: &str = r#"
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include "cJSON.h"
int main(void) {
    const char *text = "{\"name\":\"FlairiumOS\",\"version\":2,\"rust\":true,\"libs\":[\"airlibc\",\"airp\"],\"nested\":{\"pi\":3.25}}";
    cJSON *root = cJSON_Parse(text);
    if (!root) { printf("parse failed: %s\n", cJSON_GetErrorPtr()); return 1; }
    cJSON *name = cJSON_GetObjectItemCaseSensitive(root, "name");
    cJSON *ver = cJSON_GetObjectItemCaseSensitive(root, "version");
    cJSON *nested = cJSON_GetObjectItemCaseSensitive(root, "nested");
    cJSON *pi = nested ? cJSON_GetObjectItemCaseSensitive(nested, "pi") : NULL;
    printf("name=%s version=%d pi=%.2f\n", cJSON_IsString(name) ? name->valuestring : "?",
           ver ? ver->valueint : -1, pi ? pi->valuedouble : 0.0);
    cJSON *libs = cJSON_GetObjectItemCaseSensitive(root, "libs");
    int count = 0;
    cJSON *it = NULL;
    cJSON_ArrayForEach(it, libs) { if (cJSON_IsString(it)) count++; }
    printf("libs=%d first=%s\n", count, cJSON_GetArrayItem(libs, 0)->valuestring);
    char *out = cJSON_PrintUnformatted(root);
    cJSON *round = cJSON_Parse(out);
    printf("roundtrip=%d\n", cJSON_Compare(root, round, 1));
    free(out);
    cJSON_Delete(round);
    cJSON_Delete(root);
    // number formatting path uses sprintf/strtod/pow/fabs/floor
    cJSON *n = cJSON_CreateNumber(1234.5);
    char *ns = cJSON_PrintUnformatted(n);
    printf("num=%s\n", ns);
    free(ns);
    cJSON_Delete(n);
    return 0;
}
"#;

fn main() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let filter = std::env::args().nth(1);
    let out = root.join("out");
    // Build lib + crt + include
    let cargo_bin = std::env::var("CARGO").unwrap_or_else(|_| {
        let h = std::env::var("HOME").unwrap_or_default();
        let p = format!("{h}/.cargo/bin/cargo");
        if Path::new(&p).exists() { p } else { "cargo".to_string() }
    });
    let status = Command::new(&cargo_bin)
        .args(["run", "--release", "--bin", "airlibc-build"])
        .current_dir(&root)
        .status()
        .expect("run airlibc-build");
    if !status.success() {
        std::process::exit(1);
    }
    let cases = vec![
        Case { name: "core", source: CORE_C, expect: &["alloc=1", "sorted=1,2,3,4,5,7,8,9 found=7", "missing=1 errno=1"] },
        Case { name: "stdio", source: STDIO_C, expect: &["got=line1\ngot=line2\ngot=line3\ngot=X", "getline=6 [line1", "tmp=tmpdata", "pipe=pipe!", "sscanf=123 hello 2.5", "arg1=one", "arg2=two"] },
        Case { name: "math", source: MATH_C, expect: &["math=1"] },
        Case { name: "time", source: TIME_C, expect: &["gmtime=2023-11-14 22:13:20 Tue Nov 318", "back=1700000000", "y2025=1735689600", "locale=C dp=.", "root_entries=1", "uname=Linux x86_64"] },
        Case { name: "pthread", source: "", expect: &["counter=80000 rv_sum=64", "cond=42", "recursive=ok", "once=1", "tls=201 self=1", "rwlock=1000"] },
        Case { name: "dlopen", source: DL_C, expect: &["plugin: constructor ran", "plugin: hello from plugin", "add=42 scale=10.00", "missing=0x0"] },
        Case { name: "net", source: NET_C, expect: &["socketpair=air", "pton=192.168.1.7", "ntoa=192.168.1.7", "v6=2001:db8::1", "tcp=pong child=0", "localhost=127.0.0.1 port=8080", "dns=93.184.216.34 port=80", "hostbyname=93.184.216.34"] },
    ];
    let work = root.join("target/airlibc-tests");
    fs::create_dir_all(&work).expect("mkdir");
    let crt = out.join("crt1.o");
    let lib = out.join("libairlibc.a");
    let inc = out.join("include");

    let gcc = "gcc";
    let libgcc = String::from_utf8(
        Command::new(gcc).args(["-print-libgcc-file-name"]).output().expect("libgcc").stdout,
    )
    .expect("utf8")
    .trim()
    .to_string();

    let compile = |files: &[PathBuf], outbin: &Path, extra: &[&str]| -> Result<(), String> {
        let mut cmd = Command::new(gcc);
        cmd.args([
            "-nostdlib",
            "-static",
            "-no-pie",
            "-fno-stack-protector",
            "-fno-builtin",
            "-fno-asynchronous-unwind-tables",
            "-O1",
            "-Wall",
            "-Wno-unused-but-set-variable",
            "-I",
        ]);
        cmd.arg(&inc);
        for e in extra {
            cmd.arg(e);
        }
        for f in files {
            cmd.arg(f);
        }
        cmd.arg(&crt);
        cmd.arg(&lib);
        cmd.arg(&libgcc);
        cmd.arg("-o").arg(outbin);
        let output = cmd.output().map_err(|e| format!("gcc spawn: {e}"))?;
        if !output.status.success() {
            return Err(format!(
                "gcc failed:\n{}\n{}",
                String::from_utf8_lossy(&output.stdout),
                String::from_utf8_lossy(&output.stderr)
            ));
        }
        Ok(())
    };

    // dlopen plugin (built before running the dlopen case)
    {
        let plugin_src = work.join("airplugin.c");
        fs::write(&plugin_src, DL_PLUGIN_C).expect("write plugin");
        let plugin_out = work.join("libairplugin.so");
        let output = Command::new(gcc)
            .args(["-shared", "-fPIC", "-nostdlib", "-fno-stack-protector", "-fno-builtin", "-O1", "-I"])
            .arg(&inc)
            .arg(&plugin_src)
            .arg("-o")
            .arg(&plugin_out)
            .output()
            .expect("gcc plugin");
        if !output.status.success() {
            println!("PLUGIN COMPILE FAIL: {}", String::from_utf8_lossy(&output.stderr));
        }
    }

    // DNS responder for the net test (real UDP DNS query to 127.0.0.1:15353)
    let dns_src = work.join("dns_server.c");
    fs::write(&dns_src, DNS_SERVER_C).expect("write dns server");
    let dns_bin = work.join("dns_server");
    let mut dns_child = if compile(&[dns_src], &dns_bin, &[]).is_ok() {
        let c = Command::new(&dns_bin).spawn().expect("spawn dns server");
        std::thread::sleep(std::time::Duration::from_millis(150));
        Some(c)
    } else {
        println!("DNS SERVER COMPILE FAIL");
        None
    };

    let mut passed = 0;
    let mut failed = 0;
    let mut total = 0;
    for case in &cases {
        if let Some(f) = &filter {
            if case.name != f && f != "thirdparty" {
                continue;
            }
        }
        if case.name == "thirdparty" {
            continue;
        }
        total += 1;
        println!("== test: {} ==", case.name);
        let src = work.join(format!("{}.c", case.name));
        let bin = work.join(format!("{}", case.name));
        let source = if case.name == "pthread" {
            // inject the once worker before main
            PTHREAD_C.replacen("int main(void) {", &format!("{}\nint main(void) {{", PTHREAD_C_FIXED), 1)
        } else {
            case.source.to_string()
        };
        fs::write(&src, source).expect("write source");
        if let Err(e) = compile(&[src.clone()], &bin, &[]) {
            println!("COMPILE FAIL: {e}");
            failed += 1;
            continue;
        }
        let mut cmd = Command::new("timeout");
        cmd.arg("20").arg(&bin);
        if case.name == "stdio" { cmd.arg("one").arg("two"); }
        let output = cmd.current_dir(&work).output().expect("run test");
        let stdout = String::from_utf8_lossy(&output.stdout).to_string();
        let stderr = String::from_utf8_lossy(&output.stderr).to_string();
        println!("{}", stdout);
        if !stderr.is_empty() {
            println!("stderr: {}", stderr);
        }
        let mut ok = output.status.success();
        for e in case.expect {
            if !stdout.contains(e) {
                println!("MISSING EXPECTED: {e:?}");
                ok = false;
            }
        }
        if ok {
            println!("PASS: {}", case.name);
            passed += 1;
        } else {
            println!("FAIL: {} (status {:?})", case.name, output.status.code());
            failed += 1;
        }
    }

    // Third-party C library: cJSON    // Third-party C library: cJSON (real upstream source, fetched by URL).
    if filter.is_none() || filter.as_deref() == Some("thirdparty") {
        total += 1;
        println!("== test: thirdparty-cjson ==");
        let cj_dir = work.join("cjson");
        fs::create_dir_all(&cj_dir).ok();
        let cjson_c = cj_dir.join("cJSON.c");
        let cjson_h = cj_dir.join("cJSON.h");
        let get = |url: &str, path: &Path| -> bool {
            let st = Command::new("curl")
                .args(["-fsSL", "--max-time", "60", "--retry", "2", "-o"])
                .arg(path)
                .arg(url)
                .status();
            matches!(st, Ok(s) if s.success())
        };
        let fetched = cjson_c.exists()
            && cjson_h.exists()
            || (get("https://raw.githubusercontent.com/DaveGamble/cJSON/v1.7.18/cJSON.c", &cjson_c)
                && get("https://raw.githubusercontent.com/DaveGamble/cJSON/v1.7.18/cJSON.h", &cjson_h));
        if !fetched {
            println!("SKIP/FAIL: could not fetch cJSON v1.7.18");
            failed += 1;
        } else {
            let test_src = cj_dir.join("cj_test.c");
            fs::write(&test_src, CJ_LIB_TEST_C).expect("write cj test");
            let bin = cj_dir.join("cj_test");
            match compile(&[test_src, cjson_c.clone()], &bin, &[]) {
                Ok(()) => {}
                Err(e) => {
                    println!("COMPILE FAIL: {e}");
                    failed += 1;
                }
            }
            if bin.exists() {
                let output = Command::new(&bin).current_dir(&cj_dir).output().expect("run cjson");
                let stdout = String::from_utf8_lossy(&output.stdout).to_string();
                println!("{}", stdout);
                if output.status.success()
                    && stdout.contains("name=FlairiumOS version=2 pi=3.25")
                    && stdout.contains("libs=2 first=airlibc")
                    && stdout.contains("roundtrip=1")
                    && stdout.contains("num=1234.5")
                {
                    println!("PASS: thirdparty-cjson");
                    passed += 1;
                } else {
                    println!("FAIL: thirdparty-cjson (status {:?})", output.status.code());
                    failed += 1;
                }
            }
        }
    }

    if let Some(mut c) = dns_child.take() {
        let _ = c.kill();
        let _ = c.wait();
    }
    println!("\nairlibc-test: {} passed, {} failed (of {})", passed, failed, total);
    if failed > 0 {
        std::process::exit(1);
    }
}
