with GNATpolyglot; use GNATpolyglot;
with GNATpolyglot.Ada.Arrays; use GNATpolyglot.Ada.Arrays;
with GNATpolyglot.Ada.Strings; use GNATpolyglot.Ada.Strings;
with Interfaces.C; use Interfaces.C;
with System;

package Probe is
   Known_Error : exception;

   function Twice (Callback : Callback_Data; Value : int) return int
     with Export, Convention => C, External_Name => "probe_twice";
   function Combine (Left, Right : Callback_Data; Value : int) return int
     with Export, Convention => C, External_Name => "probe_combine";
   function From_Output (Callback : Callback_Data) return int
     with Export, Convention => C, External_Name => "probe_from_output";
   function Check (Callback : Callback_Data; Flag, Choice : int) return int
     with Export, Convention => C, External_Name => "probe_check";
   function With_Item (Callback : Callback_Data; Value : int) return int
     with Export, Convention => C, External_Name => "probe_with_item";
   function Get_Value (Item : System.Address) return int
     with Export, Convention => C, External_Name => "probe_get_value";
   function Apply (Item : System.Address; Callback : Callback_Data) return int
     with Export, Convention => C, External_Name => "probe_apply";
   procedure Free_Item (Item : System.Address)
     with Export, Convention => C, External_Name => "probe_free_item";
   function Free_Count return int
     with Export, Convention => C, External_Name => "probe_free_count";
   function With_Array (Callback : Callback_Data; Data : Polyglot_Array) return int
     with Export, Convention => C, External_Name => "probe_with_array";
   function With_Text (Callback : Callback_Data; Data : Polyglot_String) return int
     with Export, Convention => C, External_Name => "probe_with_text";
   function Catch_Program_Error (Callback : Callback_Data) return int
     with Export, Convention => C, External_Name => "probe_catch_program_error";
   function Catch_Known_Error (Callback : Callback_Data) return int
     with Export, Convention => C, External_Name => "probe_catch_known_error";
   function Catch_Hidden_Error (Callback : Callback_Data) return int
     with Export, Convention => C, External_Name => "probe_catch_hidden_error";
   function Fail_Known (Unused : Callback_Data; Empty : int) return int
     with Export, Convention => C, External_Name => "probe_fail_known";
   function Fail_Hidden (Unused : Callback_Data) return int
     with Export, Convention => C, External_Name => "probe_fail_hidden";
   function Known_Alloc return System.Address
     with Export, Convention => C, External_Name => "probe_known_alloc";
   function Known_Alloc_Message (Msg : Polyglot_String) return System.Address
     with Export, Convention => C, External_Name => "probe_known_alloc_message";
end Probe;
