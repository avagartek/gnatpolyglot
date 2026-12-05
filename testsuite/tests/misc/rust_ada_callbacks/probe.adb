with Ada.Exceptions; use Ada.Exceptions;
with Ada.Strings.Unbounded; use Ada.Strings.Unbounded;
with Ada.Unchecked_Conversion;
with GNATpolyglot.Exceptions; use GNATpolyglot.Exceptions;
with System.Address_To_Access_Conversions;

package body Probe is
   package Items is new System.Address_To_Access_Conversions (int);
   Freed : int := 0;
   Hidden_Error : exception;
   Hidden_Message : constant String :=
     "before" & Character'Val (0) & "after" & Character'Val (255);
   Hidden_Information : Unbounded_String;

   type Scalar_Callback is access
     function (Data : Callback_Data; Value : int) return int with Convention => C;
   type Output_Callback is access
     procedure (Data : Callback_Data; Output : System.Address) with Convention => C;
   type Check_Callback is access
     function (Data : Callback_Data; Flag, Choice : int) return int with Convention => C;
   type Item_Callback is access
     function (Data : Callback_Data; Item : System.Address) return int with Convention => C;
   type Array_Callback is access
     function (Data : Callback_Data; Array_Value : Polyglot_Array) return int with Convention => C;

   function To_Scalar is new Ada.Unchecked_Conversion (System.Address, Scalar_Callback);
   function To_Output is new Ada.Unchecked_Conversion (System.Address, Output_Callback);
   function To_Check is new Ada.Unchecked_Conversion (System.Address, Check_Callback);
   function To_Item is new Ada.Unchecked_Conversion (System.Address, Item_Callback);
   function To_Array is new Ada.Unchecked_Conversion (System.Address, Array_Callback);

   function Identify (Id : Exception_Id) return int is
     (if Id = Known_Error'Identity then 7 else Identify_Standard_Exception (Id));

   -- Match Ada2Proxy's upcall handler, which consumes the Rust occurrence.
   procedure Check_Exception is
      K : constant Kernel_Access := Get_Kernel;
      Original : Exception_Occurrence_Access := Addr_To_Exc (K.Exc_Info.Current_Exception);
      Copy : Exception_Occurrence;
   begin
      if Original /= null then
         K.Exc_Info.Current_Exception := System.Null_Address;
         Save_Occurrence (Copy, Original.all);
         Exc_Free (Original);
         Reraise_Occurrence (Copy);
      end if;
   end Check_Exception;

   function Invoke (Callback : Callback_Data; Value : int) return int is
      Result : constant int := To_Scalar (Callback.Addr) (Callback, Value);
   begin
      Check_Exception;
      return Result;
   end Invoke;

   function Twice (Callback : Callback_Data; Value : int) return int is
      First : int;
   begin
      First := Invoke (Callback, Value);
      return Invoke (Callback, First);
   exception
      when E : others => Raise_Exception (E, Identify'Access); return 0;
   end Twice;

   function Combine (Left, Right : Callback_Data; Value : int) return int is
   begin
      return Invoke (Right, Invoke (Left, Value));
   exception
      when E : others => Raise_Exception (E, Identify'Access); return 0;
   end Combine;

   function From_Output (Callback : Callback_Data) return int is
      Output : aliased int;
   begin
      To_Output (Callback.Addr) (Callback, Output'Address);
      Check_Exception;
      return Output;
   exception
      when E : others => Raise_Exception (E, Identify'Access); return 0;
   end From_Output;

   function Check (Callback : Callback_Data; Flag, Choice : int) return int is
      Result : int;
   begin
      Result := To_Check (Callback.Addr) (Callback, Flag, Choice);
      Check_Exception;
      return Result;
   exception
      when E : others => Raise_Exception (E, Identify'Access); return 0;
   end Check;

   function With_Item (Callback : Callback_Data; Value : int) return int is
      Item : aliased int := Value;
      Result : int;
   begin
      Result := To_Item (Callback.Addr) (Callback, Item'Address);
      Check_Exception;
      return Result;
   exception
      when E : others => Raise_Exception (E, Identify'Access); return 0;
   end With_Item;

   function Get_Value (Item : System.Address) return int is
     (Items.To_Pointer (Item).all);

   function Apply (Item : System.Address; Callback : Callback_Data) return int is
   begin
      return Invoke (Callback, Get_Value (Item));
   exception
      when E : others => Raise_Exception (E, Identify'Access); return 0;
   end Apply;

   procedure Free_Item (Item : System.Address) is
      pragma Unreferenced (Item);
   begin
      Freed := Freed + 1;
   end Free_Item;

   function Free_Count return int is (Freed);

   function With_Array (Callback : Callback_Data; Data : Polyglot_Array) return int is
      Result : int;
   begin
      Result := To_Array (Callback.Addr) (Callback, Data);
      Check_Exception;
      return Result;
   exception
      when E : others => Raise_Exception (E, Identify'Access); return 0;
   end With_Array;

   function With_Text (Callback : Callback_Data; Data : Polyglot_String) return int is
     (With_Array (Callback, (Data.First, Data.Last, Data.Data)));

   function Catch_Program_Error (Callback : Callback_Data) return int is
   begin
      return Invoke (Callback, 8);
   exception
      when Program_Error => return 99;
      when E : others => Raise_Exception (E, Identify'Access); return 0;
   end Catch_Program_Error;

   function Catch_Known_Error (Callback : Callback_Data) return int is
   begin
      return Invoke (Callback, 8);
   exception
      when E : Known_Error =>
         if Exception_Message (E) = "named callback error" then
            return 66;
         elsif Exception_Message (E) = "" then
            return 67;
         end if;
         return -1;
      when E : others => Raise_Exception (E, Identify'Access); return 0;
   end Catch_Known_Error;

   function Catch_Hidden_Error (Callback : Callback_Data) return int is
   begin
      return Invoke (Callback, 8);
   exception
      when E : Hidden_Error =>
         if Exception_Message (E) = Hidden_Message
           and then Ada.Exceptions.Exception_Information (E) =
             To_String (Hidden_Information)
         then
            return 71;
         end if;
         return -1;
      when E : others => Raise_Exception (E, Identify'Access); return 0;
   end Catch_Hidden_Error;

   function Fail_Known (Unused : Callback_Data; Empty : int) return int is
      pragma Unreferenced (Unused);
   begin
      if Empty /= 0 then
         Ada.Exceptions.Raise_Exception (Known_Error'Identity);
      end if;
      raise Known_Error with "named callback error";
   exception
      when E : others => Raise_Exception (E, Identify'Access); return 0;
   end Fail_Known;

   function Fail_Hidden (Unused : Callback_Data) return int is
      pragma Unreferenced (Unused);
   begin
      raise Hidden_Error with Hidden_Message;
   exception
      when E : others =>
         Hidden_Information :=
           To_Unbounded_String (Ada.Exceptions.Exception_Information (E));
         Raise_Exception (E, Identify'Access);
         return 0;
   end Fail_Hidden;

   function Known_Alloc return System.Address is
   begin
      raise Known_Error;
   exception
      when E : others => return Exc_To_Addr (Save_Occurrence (E));
   end Known_Alloc;

   function Known_Alloc_Message (Msg : Polyglot_String) return System.Address is
      Text : String (1 .. Positive (Length (Msg))) with Address => Msg.Data;
   begin
      raise Known_Error with Text;
   exception
      when E : others => return Exc_To_Addr (Save_Occurrence (E));
   end Known_Alloc_Message;
end Probe;
