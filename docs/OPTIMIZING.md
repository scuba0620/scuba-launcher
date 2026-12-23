# How we make it faster

One change at a time, measured, and easy to take back.

1. **Say what is wrong.** What you saw, where, and how often. "Water flickers by the marina at night", not "make it smooth".
2. **Pick the number first.** Choose what would prove a fix before looking at any code: hitches a minute, the 99th percentile frame time, frames without reflections.
3. **Take a baseline.** Same save, same route, same time of day, same settings, shaders already prepared. Drive it three times.
   `python3 engine/tools/session.py <Data/logs/…-runtime.log>` prints the numbers of a session.
4. **Find the cause in the log**, not by guessing. If the log cannot tell, add a line that can, and play again.
5. **One change, one branch.** New behaviour gets a switch that starts off. A plain bug fix does not need one.
6. **Test before play.** The engine's tests, with a new one that fails without the change.
7. **Measure again**, switching the option on and off in turns (off, on, off, on). One good run proves nothing: the city is different every time.
8. **Look at the picture too.** Faster and uglier is not a fix.
9. **Keep it or drop it.** Keep it if the number moved more than it moves between two equal runs. If not, delete the branch and write down what was learned.
10. **Credit** ideas and code from other projects in `engine/NOTICE.md`.

## A test route

Pick one and save the game at its start: a fast drive (a minute or two on the highway into the city), a slow drive downtown at night, and standing still by water. Frame generation off gives cleaner numbers.
