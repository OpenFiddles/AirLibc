#ifndef _AIRLIB_UNISTD_H
#define _AIRLIB_UNISTD_H
#include <stddef.h>
#include <stdint.h>
#include <sys/types.h>
#define STDIN_FILENO 0
#define STDOUT_FILENO 1
#define STDERR_FILENO 2
#define F_OK 0
#define X_OK 1
#define W_OK 2
#define R_OK 4
#define SEEK_SET 0
#define SEEK_CUR 1
#define SEEK_END 2
ssize_t read(int, void *, size_t);
ssize_t write(int, const void *, size_t);
int open(const char *, int, ...);
int openat(int, const char *, int, ...);
int close(int);
off_t lseek(int, off_t, int);
int access(const char *, int);
int unlink(const char *);
int rmdir(const char *);
int mkdir(const char *, mode_t);
int rename(const char *, const char *);
int symlink(const char *, const char *);
ssize_t readlink(const char *, char *, size_t);
int chdir(const char *);
char *getcwd(char *, size_t);
int chmod(const char *, mode_t);
int fchmod(int, mode_t);
int chown(const char *, uid_t, gid_t);
int lchown(const char *, uid_t, gid_t);
int fchown(int, uid_t, gid_t);
int dup(int);
int dup2(int, int);
int pipe(int *);
int isatty(int);
int getpid(void);
int getppid(void);
int gettid(void);
uid_t getuid(void);
uid_t geteuid(void);
gid_t getgid(void);
gid_t getegid(void);
int setuid(uid_t);
int setgid(gid_t);
int seteuid(uid_t);
int setegid(gid_t);
pid_t fork(void);
int execve(const char *, char *const[], char *const[]);
int execv(const char *, char *const[]);
int execvp(const char *, char *const[]);
pid_t wait(int *);
pid_t waitpid(pid_t, int *, int);
int kill(pid_t, int);
int raise(int);
pid_t setsid(void);
int setpgid(pid_t, pid_t);
pid_t getpgid(pid_t);
unsigned int sleep(unsigned int);
int usleep(unsigned int);
int chroot(const char *);
int chown_(const char *, uid_t, gid_t);
long sysconf(int);
int getpagesize(void);
int getdtablesize(void);
int daemon(int, int);
int gethostname(char *, size_t);
int sethostname(const char *, size_t);
int getdomainname(char *, size_t);
int setdomainname(const char *, size_t);
int fsync(int);
int fdatasync(int);
int ftruncate(int, off_t);
int truncate(const char *, off_t);
int link(const char *, const char *);
unsigned int umask(unsigned int);
int getloadavg(double *, int);
void sync(void);
ssize_t getrandom(void *, size_t, unsigned int);
void _exit(int) __attribute__((noreturn));
extern char **environ;
#define _SC_PAGESIZE 30
#define _SC_NPROCESSORS_ONLN 39
#endif
