# Desktop cover resize smoke check

A synthetic 100-book Xvfb window was resized from 1024×768 to 600×700, changing the visible grid from five columns to three. The test rapidly scrolled, observed the last cover become cached, then returned to the top and observed a cover again. Screenshots record the resized state and scroll positions. It does not measure resize races, memory or physical-device behavior.
