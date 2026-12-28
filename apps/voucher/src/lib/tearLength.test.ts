import { describe, expect, it } from "vitest";
import { tearLength, tearMinutes } from "$core/types";

describe("what tearing one Voucher adds", () => {
  it("is its full length, or what's left before Curfew", () => {
    expect(tearMinutes({ unlockMinutes: 20, curfewRoomMinutes: 300, sickLeft: null })).toBe(20);
    expect(tearMinutes({ unlockMinutes: 20, curfewRoomMinutes: 8, sickLeft: null })).toBe(8);
    expect(tearMinutes({ unlockMinutes: 20, curfewRoomMinutes: 0, sickLeft: null })).toBe(0);
  });

  it("is the full length from a Ledger too old to say", () => {
    expect(tearMinutes({ unlockMinutes: 20, curfewRoomMinutes: null, sickLeft: null })).toBe(20);
  });

  it("reads well in a sentence", () => {
    expect(tearLength({ unlockMinutes: 20, curfewRoomMinutes: 8, sickLeft: null })).toBe("8 minutes");
    expect(tearLength({ unlockMinutes: 20, curfewRoomMinutes: 1, sickLeft: null })).toBe("1 minute");
  });

  it("is nothing on a sick Day that has torn its most, whatever room is left before Curfew", () => {
    expect(tearMinutes({ unlockMinutes: 20, curfewRoomMinutes: 300, sickLeft: 0 })).toBe(0);
    expect(tearMinutes({ unlockMinutes: 20, curfewRoomMinutes: 300, sickLeft: 1 })).toBe(20);
  });
});
