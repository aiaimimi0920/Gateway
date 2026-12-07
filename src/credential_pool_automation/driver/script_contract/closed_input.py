import os
import time

# Publish the PID before closing the pipe: the driver can immediately kill us on error.
with open(__file__ + ".pid", "w", encoding="ascii") as marker:
    marker.write(str(os.getpid()))

# Close the inherited descriptor, not just the interpreter's stdin wrapper.
os.close(0)
time.sleep(12)
raise SystemExit(99)
