# wmde-calc

Calculator for WMDE: the four operations, percentages, roots, squares and reciprocals, one
memory and a history of calculations.

Written here rather than forked, so it has no upstream and is never merged from anywhere.

Arithmetic is libqalculate's, called in process through a small C++ bridge. A number stays an
exact fraction for as long as it is one: 0.1 + 0.2 is 0.3, and a third times three is one.
Definitions of the library - functions, units, currencies - are not loaded, and nothing is
ever read from the network.

Multiplication and division are done before addition and subtraction, in the order the line
above the result reads: 2 + 3 * 4 is 14.

    src/engine/        the bridge to libqalculate
    src/calculator.rs  what every key does, without a window
    src/expression.rs  the line above the result
    src/format.rs      rounding, the numeric locale, reading a pasted number
    src/worker.rs      the thread that calculates
    src/app.rs         the window

The window shows 16 significant digits and calculates with 40. Results are limited to powers
of ten between -10000 and 10000.

Keys besides the digits and the signs:

    Enter, =       result              F9             change the sign
    Backspace      last digit          %              percentage
    Delete         clear the entry     Q, R, @        square, reciprocal, root
    Escape         clear               Ctrl+H         history
    Ctrl+C, V      copy, paste         Ctrl+Shift+D   clear the history
    Ctrl+M, R, L   store, recall and clear the memory
    Ctrl+P, Q      add to and subtract from the memory
