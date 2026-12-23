/* Copyright (c) 2018 Trollforge. All rights reserved.
 *
 * Redistribution and use in source and binary forms, with or without
 * modification, are permitted provided that the following conditions
 * are met:
 * 1. Redistributions of source code must retain the above copyright
 *    notice, this list of conditions and the following disclaimer.
 * 2. Redistributions in binary form must reproduce the above copyright
 *    notice, this list of conditions and the following disclaimer in the
 *    documentation and/or other materials provided with the distribution.
 * 3. Trollforge's name may not be used to endorse or promote products
 *    derived from this software without specific prior written permission.
 */

#include <ctype.h>
#include <dirent.h>
#include <errno.h>
#include <fcntl.h>
#include <getopt.h>
#include <iconv.h>
#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sysexits.h>
#include <unistd.h>

#include <sys/mman.h>
#include <sys/queue.h>
#include <sys/stat.h>
#include <sys/time.h>
#include <sys/types.h>

#ifdef DEBUG
#define DEBUG 1
#endif /* DEBUG */

#define OUTLN_FNT 0
#define BLOCK_FNT 1
#define COLOR_FNT 2

#define NUM_CHARS 94

/* 4 bytes + '\0' */
#define MAX_UTFSTR	5

#define LEFT_JUSTIFY	0
#define RIGHT_JUSTIFY	1
#define CENTER_JUSTIFY	2

#define DEFAULT_WIDTH	80

#define COLOR_ANSI	0
#define COLOR_MIRC	1

#define ENC_UNICODE	0
#define ENC_ANSI	1

#ifndef FONT_DIR
#define FONT_DIR	"fonts"
#endif /* FONT_DIR */

#ifndef FONT_EXT
#define FONT_EXT	"tdf"
#endif /* FONT_EXT */

#ifndef DEFAULT_FONT
#define DEFAULT_FONT	"brndamgx" /* seems most complete */
#endif /* DEFAULT_FONT */

typedef struct opt_s {
	uint8_t justify;
	uint8_t width;
	uint8_t color;
	uint8_t encoding;
	const char *font_selection;
	int outline_style;
	char blink;
	int foreground;
	bool random;
	bool info;
} opt_t;

typedef struct cell_s {
	uint8_t color;
	char utfchar[MAX_UTFSTR];
	bool opaque;
} cell_t;

typedef struct glyph_s {
	uint8_t width;
	int height;
	int baseline_height;
	cell_t *cell;
} glyph_t;

typedef struct font_s {
	uint8_t fonttype;
	uint8_t spacing;
	uint16_t charlist[NUM_CHARS];
	uint8_t *data;
	size_t data_size;
	glyph_t *glyphs[NUM_CHARS];
	int height;
} font_t;

struct dirname_s {
	char *str;
	SLIST_ENTRY(dirname_s) stuff;
};

const char* charlist = "!\"#$%&'()*+,-./0123456789:;<=>?@ABCDEFGHIJKLMNO"
		       "PQRSTUVWXYZ[\\]^_`abcdefghijklmnopqrstuvwxyz{|}~";

opt_t opt;

/* TheDraw 4.63 outline styles, with solid space normalized. */
static const uint8_t outline_styles[19][16] = {
	{ 0x20, 0xc4, 0xc4, 0xb3, 0xb3, 0xda, 0xbf, 0xda, 0xbf, 0xc0, 0xd9, 0xc0, 0xd9, 0xb4, 0xc3,
	    0x20 },
	{ 0x20, 0xcd, 0xc4, 0xb3, 0xb3, 0xd5, 0xb8, 0xda, 0xbf, 0xd4, 0xbe, 0xc0, 0xd9, 0xb5, 0xc3,
	    0x20 },
	{ 0x20, 0xc4, 0xcd, 0xb3, 0xb3, 0xda, 0xbf, 0xd5, 0xb8, 0xc0, 0xd9, 0xd4, 0xbe, 0xb4, 0xc6,
	    0x20 },
	{ 0x20, 0xcd, 0xcd, 0xb3, 0xb3, 0xd5, 0xb8, 0xd5, 0xb8, 0xd4, 0xbe, 0xd4, 0xbe, 0xb5, 0xc6,
	    0x20 },
	{ 0x20, 0xc4, 0xc4, 0xba, 0xb3, 0xd6, 0xbf, 0xda, 0xb7, 0xc0, 0xbd, 0xd3, 0xd9, 0xb6, 0xc3,
	    0x20 },
	{ 0x20, 0xcd, 0xc4, 0xba, 0xb3, 0xc9, 0xb8, 0xda, 0xb7, 0xd4, 0xbc, 0xd3, 0xd9, 0xb9, 0xc3,
	    0x20 },
	{ 0x20, 0xc4, 0xcd, 0xba, 0xb3, 0xd6, 0xbf, 0xd5, 0xbb, 0xc0, 0xbd, 0xc8, 0xbe, 0xb6, 0xc6,
	    0x20 },
	{ 0x20, 0xcd, 0xcd, 0xba, 0xb3, 0xc9, 0xb8, 0xd5, 0xbb, 0xd4, 0xbc, 0xc8, 0xbe, 0xb9, 0xc6,
	    0x20 },
	{ 0x20, 0xc4, 0xc4, 0xb3, 0xba, 0xda, 0xb7, 0xd6, 0xbf, 0xd3, 0xd9, 0xc0, 0xbd, 0xb4, 0xc7,
	    0x20 },
	{ 0x20, 0xcd, 0xc4, 0xb3, 0xba, 0xd5, 0xbb, 0xd6, 0xbf, 0xc8, 0xbe, 0xc0, 0xbd, 0xb5, 0xc7,
	    0x20 },
	{ 0x20, 0xc4, 0xcd, 0xb3, 0xba, 0xda, 0xb7, 0xc9, 0xb8, 0xd3, 0xd9, 0xd4, 0xbc, 0xb4, 0xcc,
	    0x20 },
	{ 0x20, 0xcd, 0xcd, 0xb3, 0xba, 0xd5, 0xbb, 0xc9, 0xb8, 0xc8, 0xbe, 0xd4, 0xbc, 0xb5, 0xcc,
	    0x20 },
	{ 0x20, 0xc4, 0xc4, 0xba, 0xba, 0xd6, 0xb7, 0xd6, 0xb7, 0xd3, 0xbd, 0xd3, 0xbd, 0xb6, 0xc7,
	    0x20 },
	{ 0x20, 0xcd, 0xc4, 0xba, 0xba, 0xc9, 0xbb, 0xd6, 0xb7, 0xc8, 0xbc, 0xd3, 0xbd, 0xb9, 0xc7,
	    0x20 },
	{ 0x20, 0xc4, 0xcd, 0xba, 0xba, 0xd6, 0xb7, 0xc9, 0xbb, 0xd3, 0xbd, 0xc8, 0xbc, 0xb6, 0xcc,
	    0x20 },
	{ 0x20, 0xcd, 0xcd, 0xba, 0xba, 0xc9, 0xbb, 0xc9, 0xbb, 0xc8, 0xbc, 0xc8, 0xbc, 0xb9, 0xcc,
	    0x20 },
	{ 0x20, 0xdc, 0xdc, 0xdb, 0xdb, 0xdc, 0xdc, 0xdc, 0xdc, 0xdb, 0xdb, 0xdb, 0xdb, 0xdb, 0xdb,
	    0x20 },
	{ 0x20, 0xdf, 0xdf, 0xdb, 0xdb, 0xdb, 0xdb, 0xdb, 0xdb, 0xdf, 0xdf, 0xdf, 0xdf, 0xdb, 0xdb,
	    0x20 },
	{ 0x20, 0xdf, 0xdc, 0xde, 0xdd, 0xde, 0xdd, 0xdc, 0xdc, 0xdf, 0xdf, 0xde, 0xdd, 0xdb, 0xdb,
	    0x20 },
};

void usage(void);
font_t* loadfont(char* fn);
void readchar(int i, glyph_t* glyph, font_t* font);

void ibmtoutf8(char* a, char* u);
void printcolor(uint8_t color, uint8_t fonttype);
int lookupchar(char c, const font_t* font);

void printcell(char* utfchar, uint8_t color);
void printrow(const glyph_t* glyph, int row, uint8_t fonttype);
void printstr(const char* str, font_t* font);

void
usage(void)
{
	fprintf(stderr, "usage: tdfiglet [options] input\n");
	fprintf(stderr, "\n");
	fprintf(stderr, "    -f [font] Specify font file used.\n");
	fprintf(stderr, "    -j l|r|c  Justify left, right, or center.  Default is left.\n");
	fprintf(stderr, "    -w n      Set screen width.  Default is 80.\n");
	fprintf(stderr, "    -c a|m    Color format ANSI or mirc.  Default is ANSI.\n");
	fprintf(stderr, "    -e u|a    Encode as unicode or ASCII.  Default is unicode.\n");
	fprintf(stderr, "    -i        List font blocks.\n");
	fprintf(stderr, "    -n index|name Select font block (default 0).\n");
	fprintf(stderr, "    -o 0..18  Outline style (default 9).\n");
	fprintf(stderr, "    -F 0..255 ANSI foreground for block/outline fonts.\n");
	fprintf(stderr, "    -b i|b|c  Ignore blink, ANSI blink, or iCE color.\n");
	fprintf(stderr, "    -r        Use random font.\n");
	fprintf(stderr, "    -h        Print usage.\n");
	fprintf(stderr, "\n");
	exit(EX_USAGE);
}

int main(int argc, char* argv[])
{
	font_t* font = NULL;
	int o;

	opt.justify = LEFT_JUSTIFY;
	opt.width = 80;
	opt.info = false;
	opt.encoding = ENC_UNICODE;
	opt.random = false;
	opt.font_selection = "0";
	opt.outline_style = 9;
	opt.blink = 'i';
	opt.foreground = -1;
	char* fontfile = NULL;

	struct timeval tv;

	DIR* d;
	struct dirent* dir;
	SLIST_HEAD(, dirname_s) head = SLIST_HEAD_INITIALIZER(dirname_s);
	SLIST_INIT(&head);
	struct dirname_s *dp;

	int r = 0;
	int dll = 0;

	while((o = getopt(argc, argv, "f:w:j:c:e:n:o:b:F:irh")) != -1) {
		switch (o) {
			case 'f':
				fontfile = optarg;
				break;
			case 'w':
				opt.width = atoi(optarg);
				break;
			case 'j':
				switch (optarg[0]) {
					case 'l':
						opt.justify = LEFT_JUSTIFY;
						break;
					case 'r':
						opt.justify = RIGHT_JUSTIFY;
						break;
					case 'c':
						opt.justify = CENTER_JUSTIFY;
						break;
					default:
						usage();
				}
				break;
			case 'c':
				switch (optarg[0]) {
					case 'a':
						opt.color = COLOR_ANSI;
						break;
					case 'm':
						opt.color = COLOR_MIRC;
						break;
					default:
						usage();
				}
				break;
			case 'e':
				switch (optarg[0]) {
					case 'a':
						opt.encoding = ENC_ANSI;
						break;
					case 'u':
						opt.encoding = ENC_UNICODE;
						break;
					default:
						usage();
					}
					break;
			case 'n':
				opt.font_selection = optarg;
				break;
			case 'F': {
				char* end;
				long foreground = strtol(optarg, &end, 10);
				if (end == optarg || *end || foreground < 0 || foreground > 255)
					usage();
				opt.foreground = (int)foreground;
				break;
			}
			case 'o': {
				char* end;
				long style = strtol(optarg, &end, 10);
				if (end == optarg || *end || style < 0 || style > 18)
					usage();
				opt.outline_style = (int)style;
				break;
			}
			case 'b':
				if (strlen(optarg) != 1 || !strchr("ibc", optarg[0]))
					usage();
				opt.blink = optarg[0];
				break;
			case 'i':
				opt.info = true;
				break;
			case 'r':
				opt.random = true;
				break;
			case 'h':
				/* fallthrough */
			default:
				usage();
		}
	}

	argc -= optind;
	argv += optind;

	if (argc < 1 && !opt.info) {
		usage();
	}

	if (!fontfile) {
		if (!opt.random) {
			fontfile = DEFAULT_FONT;
		} else {
			d = opendir(FONT_DIR);
			if (!d) {
				fprintf(stderr, "Error: unable to read %s\n",
					FONT_DIR);
				exit(1);
			}

			while ((dir = readdir(d))) {
				if (strstr(dir->d_name, FONT_EXT)) {
					dp = malloc(sizeof(struct dirname_s));
					dp->str = calloc(1, 1024);
					strcpy(dp->str, dir->d_name);
					SLIST_INSERT_HEAD(&head, dp, stuff);
					dll++;
				}
			}
			closedir(d);

			gettimeofday(&tv, NULL);

			srand(tv.tv_usec);
			r = dll ? rand() % dll : 0;

			dp = SLIST_FIRST(&head);
			for (int i = 0; i < r; i++) {
				dp = SLIST_NEXT(dp, stuff);
			}

			if (dp && dp->str) {
				fontfile = dp->str;
			} else {
				fontfile = DEFAULT_FONT;
			}
		}
	}

	font = loadfont(fontfile);

	printf("\n");

	for (int i = 0; i < argc; i++) {
		printstr(argv[i], font);
		printf("\n");
	}

	for (int i = 0; i < NUM_CHARS; i++) {
		if (font->glyphs[i]) {
			free(font->glyphs[i]->cell);
			free(font->glyphs[i]);
		}
	}
	free(font);
	return(0);
}

font_t
*loadfont(char *fn_arg)
{

	font_t *font;
	uint8_t *map = NULL;
	int fd;
	struct stat st;
	size_t len;
	char *fn = NULL;

	const char *magic = "\x13TheDraw FONTS file\x1a";

	size_t path_size = strlen(fn_arg) + 1;
	bool bare_name = !strchr(fn_arg, '/');
	bool add_extension = bare_name && !strchr(fn_arg, '.');
	if (bare_name)
		path_size += strlen(FONT_DIR) + 1;
	if (add_extension)
		path_size += strlen(FONT_EXT) + 1;
	fn = malloc(path_size);
	if (fn == NULL) {
		perror(NULL);
		exit(EX_OSERR);
	}
	if (add_extension)
		snprintf(fn, path_size, "%s/%s.%s", FONT_DIR, fn_arg, FONT_EXT);
	else if (bare_name)
		snprintf(fn, path_size, "%s/%s", FONT_DIR, fn_arg);
	else
		snprintf(fn, path_size, "%s", fn_arg);

	fd = open(fn, O_RDONLY);

	if (fd < 0) {
		perror(NULL);
		exit(EX_NOINPUT);
	}

	if (opt.info) {
		printf("file: %s\n", fn);
	}

	font = malloc(sizeof(font_t));

	if (fstat(fd, &st)) {
		perror(NULL);
		exit(EX_OSERR);
	}

	len = st.st_size;
	if (len < 233) {
		fprintf(stderr, "Invalid font file: %s\n", fn);
		exit(EX_NOINPUT);
	}

	map = mmap(0, len, PROT_READ, MAP_PRIVATE, fd, 0);

	if (map == MAP_FAILED) {
		perror(NULL);
		exit(EX_OSERR);
	}

	close(fd);

	if (!font) {
		perror(NULL);
		exit(EX_OSERR);
	}

	if (memcmp(magic, map, 20)) {
		fprintf(stderr, "Invalid font file: %s\n", fn);
		exit(EX_NOINPUT);
	}
	bool found = false;
	char* selection_end;
	long selected_index = strtol(opt.font_selection, &selection_end, 10);
	bool numeric = selection_end != opt.font_selection && *selection_end == '\0';
	size_t index = 0;
	for (size_t pos = 20; len - pos >= 213; index++) {
		uint8_t* hdr = map + pos;
		uint16_t size = (uint16_t)hdr[23] | ((uint16_t)hdr[24] << 8);
		if (pos != 20 && (memcmp(hdr, "\x55\xaa\x00\xff", 4) || size == 0))
			break;
		size_t data_size = len - pos - 213;
		if (size && size < data_size)
			data_size = size;
		uint8_t namelen = hdr[4];
		if (namelen > 16 || hdr[21] > COLOR_FNT) {
			fprintf(stderr, "Invalid font block in %s\n", fn);
			exit(EX_NOINPUT);
		}
		char name[16 * MAX_UTFSTR + 1] = {0};
		for (int i = 0; i < namelen && hdr[5+i]; i++) {
			char character[MAX_UTFSTR] = {0};
			ibmtoutf8((char *)&hdr[5+i], character);
			strcat(name, character);
		}
		if (opt.info)
			printf("%zu: %s (type %u, spacing %u)\n", index, name, hdr[21], hdr[22]);
		if (!found
		    && ((numeric && selected_index >= 0 && (size_t)selected_index == index)
			|| (!numeric && !strcmp(opt.font_selection, name)))) {
			found = true;
			font->fonttype = hdr[21];
			font->spacing = hdr[22];
			for (int i = 0; i < NUM_CHARS; i++)
				font->charlist[i]
				    = (uint16_t)hdr[25 + 2 * i] | ((uint16_t)hdr[26 + 2 * i] << 8);
			font->data = hdr + 213;
			font->data_size = data_size;
			if (!opt.info)
				break;
		}
		pos += 213 + data_size;
	}
	if (!found) {
		fprintf(stderr, "Font block not found: %s\n", opt.font_selection);
		exit(EX_NOINPUT);
	}
	free(fn);
	font->height = 0;
	for (int i = 0; i < NUM_CHARS; i++) {
		font->glyphs[i] = NULL;
		if (font->charlist[i] == 0xffff)
			continue;
		if ((size_t)font->charlist[i] + 2 > font->data_size) {
			fprintf(stderr, "Invalid glyph offset for '%c'\n", charlist[i]);
			exit(EX_NOINPUT);
		}
		glyph_t* glyph = calloc(1, sizeof(glyph_t));
		if (!glyph) {
			perror(NULL);
			exit(EX_OSERR);
		}
		font->glyphs[i] = glyph;
		readchar(i, glyph, font);
		if (glyph->height > font->height)
			font->height = glyph->height;
	}
	for (int i = 0; i < NUM_CHARS; i++) {
		glyph_t* glyph = font->glyphs[i];
		if (!glyph || !glyph->width)
			continue;
		size_t old_size = (size_t)glyph->width * glyph->height;
		size_t new_size = (size_t)glyph->width * font->height;
		if (new_size == old_size)
			continue;
		cell_t* cells = realloc(glyph->cell, new_size * sizeof(cell_t));
		if (!cells) {
			perror(NULL);
			exit(EX_OSERR);
		}
		glyph->cell = cells;
		for (size_t j = old_size; j < new_size; j++)
			cells[j] = (cell_t) { .utfchar = " " };
	}
	munmap(map, len);
	font->data = NULL;
	return font;
}

void readchar(int i, glyph_t* glyph, font_t* font)
{
	if (font->charlist[i] == 0xffff) {
		printf("char not found\n");
		return;
	}

	size_t start = font->charlist[i];
	size_t end = font->data_size;
	for (int j = 0; j < NUM_CHARS; j++) {
		size_t offset = font->charlist[j];
		if (offset != 0xffff && offset > start && offset < end) {
			end = offset;
		}
	}
	if (end - start < 2) {
		fprintf(stderr, "Truncated glyph header for '%c'\n", charlist[i]);
		exit(EX_NOINPUT);
	}
	uint8_t* p = font->data + start;
	const uint8_t* limit = font->data + end;

	uint8_t ch;
	uint8_t color;

	glyph->width = *p;
	p++;
	glyph->height = *p;
	glyph->baseline_height = *p;
	p++;

	int row = 0, col = 0;
	int width = glyph->width;
	uint8_t* stream = p;
	// First scan determines the actual row count, including descenders.
	while (p < limit && (ch = *p++)) {
		if (ch == '\r') {
			row++;
			continue;
		}
		if (ch == '&' && p < limit && (*p == '\r' || *p == 0))
			continue;
		if (font->fonttype == COLOR_FNT) {
			if (p == limit) {
				fprintf(stderr, "Missing glyph color byte for '%c'\n", charlist[i]);
				exit(EX_NOINPUT);
			}
			p++;
		}
		if (row + 1 > glyph->height)
			glyph->height = row + 1;
		if (glyph->height > 255) {
			fprintf(stderr, "Glyph exceeds 255 rows\n");
			exit(EX_NOINPUT);
		}
	}
	size_t count = (size_t)width * glyph->height;
	glyph->cell = calloc(count ? count : 1, sizeof(cell_t));
	if (!glyph->cell) {
		perror(NULL);
		exit(EX_OSERR);
	}
	for (size_t j = 0; j < count; j++)
		glyph->cell[j].utfchar[0] = ' ';
	row = 0;
	p = stream;
	while (p < limit && (ch = *p++)) {
		if (ch == '\r') {
			row++;
			col = 0;
			continue;
		}
		if (ch == '&' && p < limit && (*p == '\r' || *p == 0))
			continue;
		color = font->fonttype == COLOR_FNT ? *p++ : 0;
		if (col >= width)
			continue;
		bool opaque = ch > ' ';
		if (ch < 0x20 || ch == 0xf7 || (font->fonttype != COLOR_FNT && ch == 0xff))
			ch = ' ';
		if (font->fonttype == OUTLN_FNT && ch >= '@' && ch <= 'O')
			ch = outline_styles[opt.outline_style][ch - '@'];
		cell_t* cell = &glyph->cell[row * width + col++];
		if (opt.encoding == ENC_UNICODE)
			ibmtoutf8((char*)&ch, cell->utfchar);
		else
			cell->utfchar[0] = ch;
		cell->color = color;
		cell->opaque = opaque;
	}
}

int lookupchar(char c, const font_t* font)
{
	for (int i = 0; i < NUM_CHARS; i++) {
		if (charlist[i] == c && font->charlist[i] != 0xffff)
			return i;
	}

	return -1;
}

void ibmtoutf8(char* a, char* u)
{
	static iconv_t conv = (iconv_t)0;

	size_t inchsize = 1;
	size_t outchsize = MAX_UTFSTR;

	if (!conv) {
		conv = iconv_open("UTF-8", "CP437");
	}

	iconv(conv, &a, &inchsize, &u, &outchsize);

	return;
}

void
printcolor(uint8_t color, uint8_t fonttype)
{

	uint8_t fg = color & 0x0f;
	uint8_t bg = (color & 0xf0) >> 4;

	/* thedraw colors                                     BRT BRT BRT BRT BRT BRT BRT BRT */
	/* thedraw colors     BLK BLU GRN CYN RED MAG BRN GRY BLK BLU GRN CYN RED PNK YLW WHT */
	uint8_t fgacolors[] = {30, 34, 32, 36, 31, 35, 33, 37, 90, 94, 92, 96, 91, 95, 93, 97};
	uint8_t bgacolors[] = {40, 44, 42, 46, 41, 45, 43, 47};
	uint8_t fgmcolors[] = { 1,  2,  3, 10,  5,  6,  7, 15, 14,  12, 9, 11,  4, 13,  8,  0};
	uint8_t bgmcolors[] = { 1,  2,  3, 10,  5,  6,  7, 15, 14,  12, 9, 11,  4, 13,  8,  0};

	if (opt.color == COLOR_ANSI) {
		printf("\x1b[");
		if (opt.blink == 'b' && (bg & 8))
			printf("5;");
		if (fonttype != COLOR_FNT && opt.foreground >= 0)
			printf("38;5;%d;", opt.foreground);
		else
			printf("%d;", fgacolors[fg]);
		printf("%dm", bgacolors[bg & 0x07] + ((opt.blink == 'c' && (bg & 8)) ? 60 : 0));
	} else {
		printf("\x03");
		printf("%d,", fgmcolors[fg]);
		printf("%d", bgmcolors[bg]);
	}
}

static void printcells(const cell_t* cells, size_t width, uint8_t fonttype)
{
	const char* utfchar;
	uint8_t color;
	size_t i;
	uint8_t lastcolor = 0;

	for (i = 0; i < width; i++) {
		utfchar = cells[i].utfchar;
		color = fonttype == COLOR_FNT ? cells[i].color : 7;

		if (i == 0 || color != lastcolor) {
			if (i && opt.color == COLOR_ANSI && opt.blink == 'b' && (lastcolor & 0x80)
			    && !(color & 0x80))
				printf("\x1b[25m");
			printcolor(color, fonttype);
			lastcolor = color;
		}

		printf("%s", utfchar);
	}

	if (width) {
		if (opt.color == COLOR_ANSI)
			printf("\x1b[0m");
		else
			printf("\x03");
	}
}

void printrow(const glyph_t* glyph, int row, uint8_t fonttype)
{
	printcells(glyph->cell + glyph->width * row, glyph->width, fonttype);
}

typedef struct canvas_row_s {
	cell_t* cells;
	size_t width;
} canvas_row_t;

// Render each line at its carriage-return origin, preserving earlier
// descenders wherever the newly drawn glyphs have transparent cells.
static void printlines(const char* str, font_t* font)
{
	canvas_row_t* canvas = NULL;
	size_t rows = 0, y = 0;
	const char* start = str;
	for (;;) {
		const char* end = start + strcspn(start, "\r\n");
		size_t width = 0, height = 0, baseline = 0;
		for (const char* p = start; p < end; p++) {
			int n = lookupchar(*p, font);
			if (n == -1)
				continue;
			glyph_t* g = font->glyphs[n];
			width += g->width + font->spacing;
			if ((size_t)g->height > height)
				height = g->height;
			if ((size_t)g->baseline_height > baseline)
				baseline = g->baseline_height;
		}
		size_t available = opt.width > 0 && (size_t)opt.width > width ? (size_t)opt.width - width : 0;
		size_t padding = opt.justify == CENTER_JUSTIFY ? available / 2 :
		    opt.justify == RIGHT_JUSTIFY ? available : 0;
		if (y + height > rows) {
			canvas_row_t* next = realloc(canvas, (y + height) * sizeof(*canvas));
			if (!next) {
				perror(NULL);
				exit(EX_OSERR);
			}
			canvas = next;
			while (rows < y + height)
				canvas[rows++] = (canvas_row_t){0};
		}
		for (size_t row = y; row < y + height; row++) {
			canvas_row_t* dst = &canvas[row];
			if (dst->width < padding + width) {
				cell_t* next = realloc(dst->cells, (padding + width) * sizeof(*next));
				if (!next) {
					perror(NULL);
					exit(EX_OSERR);
				}
				dst->cells = next;
				while (dst->width < padding + width)
					dst->cells[dst->width++] = (cell_t){0};
			}
		}
		size_t x = padding;
		for (const char* p = start; p < end; p++) {
			int n = lookupchar(*p, font);
			if (n == -1)
				continue;
			glyph_t* g = font->glyphs[n];
			for (int row = 0; row < g->height; row++) {
				for (int col = 0; col < g->width; col++) {
					cell_t cell = g->cell[row * g->width + col];
					if (cell.opaque)
						canvas[y + row].cells[x + col] = cell;
				}
			}
			x += g->width + font->spacing;
		}
		if (!*end)
			break;
		y += baseline ? baseline : 1;
		start = end + (*end == '\r' && end[1] == '\n' ? 2 : 1);
	}
	for (size_t row = 0; row < rows; row++) {
		canvas_row_t* src = &canvas[row];
		for (size_t start = 0; start < src->width;) {
			if (!src->cells[start].opaque) {
				putchar(' ');
				start++;
				continue;
			}
			size_t end = start + 1;
			while (end < src->width && src->cells[end].opaque)
				end++;
			printcells(src->cells + start, end - start, font->fonttype);
			start = end;
		}
		printf(opt.color == COLOR_ANSI ? "\x1b[0m\n" : "\x03\r\n");
		free(src->cells);
	}
	free(canvas);
}

void printstr(const char* str, font_t* font)
{
	if (strpbrk(str, "\r\n")) {
		printlines(str, font);
		return;
	}
	int maxheight = 0;
	int linewidth = 0;
	int len = strlen(str);
	int padding = 0;
	int n = 0;

	for (int i = 0; i < len; i++) {
		glyph_t* g;

		n = lookupchar(str[i], font);

		if (n == -1) {
			continue;
		}

		g = font->glyphs[n];

		if (g->height > maxheight) {
			maxheight = g->height;
		}

		linewidth += g->width + font->spacing;
	}

	if (opt.justify == CENTER_JUSTIFY) {
		padding = (opt.width - linewidth) / 2;
	} else if (opt.justify == RIGHT_JUSTIFY) {
		padding = (opt.width - linewidth);
	}

	for (int i = 0; i < maxheight; i++) {
		for (int i = 0; i < padding; ++i) {
			printf(" ");
		}

		for (int c = 0; c < strlen(str); c++) {
			n = lookupchar(str[c], font);

			if (n == -1) {
				continue;
			}

			glyph_t* g = font->glyphs[n];
			printrow(g, i, font->fonttype);

			if (opt.color == COLOR_ANSI) {
				printf("\x1b[0m");
			} else {
				printf("\x03");
			}

			for (int s = 0; s < font->spacing; s++) {
				printf(" ");
			}
		}

		if (opt.color == COLOR_ANSI) {
			printf("\x1b[0m\n");
		} else {
			printf("\x03\r\n");
		}
	}
}
