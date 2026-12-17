#ifndef _AIRLIB_CTYPE_H
#define _AIRLIB_CTYPE_H
int isalpha(int);
int isdigit(int);
int isalnum(int);
int isspace(int);
int isblank(int);
int isupper(int);
int islower(int);
int isxdigit(int);
int ispunct(int);
int isprint(int);
int isgraph(int);
int iscntrl(int);
int isascii(int);
int tolower(int);
int toupper(int);
int toascii(int);
unsigned short **__ctype_b_loc(void);
int **__ctype_tolower_loc(void);
int **__ctype_toupper_loc(void);
#endif
