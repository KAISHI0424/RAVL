/* T2858: keys for AVL's plot window, for tools/run_avl_plots.sh.
 *
 * AVL's mode animation (MODE's X) takes its commands as keys typed in the plot
 * window, which a script can't type. Linked into AVL with
 * -Wl,--wrap=getcursorxy_, this takes the place of plotlib's GETCURSORXY
 * (plt_base.f): each call gives the next character of the file "cursor" in the
 * current folder (line ends left out; a blank, which ends the animation, after
 * the last), with the cursor far outside the plot, so that X asks for the
 * root's sigma and omega. AVL itself is unchanged. */
#include <stddef.h>
#include <stdio.h>

void __wrap_getcursorxy_(double *x, double *y, char *key, size_t length)
{
    static FILE *keys = NULL;
    int c;

    (void)length;
    if (keys == NULL)
        keys = fopen("cursor", "r");
    do
        c = keys == NULL ? EOF : getc(keys);
    while (c == '\n');
    *x = -1.0e6;
    *y = -1.0e6;
    *key = c == EOF ? ' ' : (char)c;
}
