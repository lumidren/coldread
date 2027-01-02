# -*- coding: utf-8 -*-
"""Every hardware check that needs nothing but Python and rustc, in one go. Exit code 1 if anything is wrong.

    python3 hardware/tools/check_all.py           generated files, netlists, copper, and the breaks on DOUBLE (about five minutes)
    python3 hardware/tools/check_all.py --deep    also breaks COLDREAD on purpose (about four minutes more)

KiCad's own verdict is not run here. build.py refuses the stored one if it belongs to other files.
"""
import os
import subprocess
import sys

HERE = os.path.dirname(os.path.abspath(__file__))


def main():
    jobs = [('everything built from the descriptions is what is in the repo, and passes', ['build.py', '--check']), ('the pin tables of the firmware are those of the board', ['firmware_pins.py', '--check']), ('the checks notice a broken DOUBLE', ['selftest.py', 'double']),
            ('the heat calculation still gives what is published, and its limits hold', ['heat.py', '--check'])]
    if '--deep' in sys.argv:
        jobs.append(('the checks notice a broken COLDREAD', ['selftest.py', 'coldread']))
    bad = 0
    for what, args in jobs:
        print('-- ' + what, flush=True)
        code = subprocess.call([sys.executable, os.path.join(HERE, args[0])] + args[1:])
        bad += code != 0
    print('hardware: ' + ('all checks passed' if not bad else '%d CHECK(S) FAILED' % bad))
    return 1 if bad else 0


if __name__ == '__main__':
    sys.exit(main())
