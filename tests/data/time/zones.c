// Copyright 2009 The Go Authors. All rights reserved.
// Use of this source code is governed by a BSD-style
// license that can be found in the LICENSE file.
//
// Pacific rules from go1.0.1 src/pkg/time/zoneinfo_windows.go.
// See upstream/go1.0.1/LICENSE and PATENTS.
#include <windows.h>
#include <stdlib.h>
#include <string.h>

DWORD gown_test_zone(TIME_ZONE_INFORMATION *tz) {
    memset(tz, 0, sizeof(*tz));
    if (getenv("GOWN_TEST_PACIFIC")) {
        tz->Bias = 480;
        memcpy(tz->StandardName, L"Pacific Standard Time", sizeof(L"Pacific Standard Time"));
        tz->StandardDate = (SYSTEMTIME){0, 11, 0, 1, 2, 0, 0, 0};
        memcpy(tz->DaylightName, L"Pacific Daylight Time", sizeof(L"Pacific Daylight Time"));
        tz->DaylightDate = (SYSTEMTIME){0, 3, 0, 2, 2, 0, 0, 0};
        tz->DaylightBias = -60;
        return TIME_ZONE_ID_STANDARD;
    }
    // Neither bias adjustment applies when the transition month is zero.
    tz->Bias = -540;
    tz->StandardBias = 90;
    tz->DaylightBias = -60;
    memcpy(tz->StandardName, L"Korea Standard Time", sizeof(L"Korea Standard Time"));
    return TIME_ZONE_ID_UNKNOWN;
}
