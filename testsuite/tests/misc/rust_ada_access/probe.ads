with Interfaces.C; use Interfaces.C;
with GNATpolyglot.Ada.Arrays; use GNATpolyglot.Ada.Arrays;
with System;

package Probe is
   function New_Item (Initial : int) return System.Address
     with Export, Convention => C, External_Name => "probe_new_item";
   function New_Linked (Link : System.Address) return System.Address
     with Export, Convention => C, External_Name => "probe_new_linked";
   procedure Free_Item (Item : System.Address)
     with Export, Convention => C, External_Name => "probe_free_item";
   function Get_Value (Item : System.Address) return System.Address
     with Export, Convention => C, External_Name => "probe_get_value";
   function Get_Link (Item : System.Address) return System.Address
     with Export, Convention => C, External_Name => "probe_get_link";
   procedure Set_Link (Item, Link : System.Address)
     with Export, Convention => C, External_Name => "probe_set_link";
   procedure Release_Link (Item : System.Address)
     with Export, Convention => C, External_Name => "probe_release_link";
   function New_Access (Initial : int) return System.Address
     with Export, Convention => C, External_Name => "probe_new_access";
   function Read (Item : System.Address) return int
     with Export, Convention => C, External_Name => "probe_read";
   procedure Write (Item : System.Address; Value : int)
     with Export, Convention => C, External_Name => "probe_write";
   function Constant_Item return System.Address
     with Export, Convention => C, External_Name => "probe_constant_item";
   procedure Retain (Item : System.Address)
     with Export, Convention => C, External_Name => "probe_retain";
   function Retained return System.Address
     with Export, Convention => C, External_Name => "probe_retained";
   procedure Release
     with Export, Convention => C, External_Name => "probe_release";
   function Release_Count return int
     with Export, Convention => C, External_Name => "probe_release_count";
   procedure Update (Slot : access System.Address; Action : int)
     with Export, Convention => C, External_Name => "probe_update";

   function Array_Echo (Value : Polyglot_Array) return Polyglot_Array
     with Export, Convention => C, External_Name => "probe_array_echo";
   procedure Clear_Array (Slot : access Polyglot_Array)
     with Export, Convention => C, External_Name => "probe_clear_array";
   function String_Echo (Value : Polyglot_Array) return Polyglot_Array
     with Export, Convention => C, External_Name => "probe_string_echo";
end Probe;
